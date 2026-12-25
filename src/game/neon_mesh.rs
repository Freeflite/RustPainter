// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! Finds the neon sign's paintable area on a screenshot of the neon editor: the chain-link
//! mesh, left of the panel and the favourites column.
//!
//! The editor's backdrop is flat dark grey and the mesh wires are brighter, so the mesh is
//! the big block where bright pixels turn up all over. A coarse grid of cells finds the
//! block: the posts above and below it and the power box are too narrow to count, and the
//! top bar and the menus at the side are separate blocks. Each edge is then refined pixel by
//! pixel to where the wire density drops below a fifth of the inside's. That density is the
//! 4th lowest of 8 strips across the sign, so a hanging cable or a torn corner barely moves
//! an edge. Paint on the mesh is bright too, so it counts as mesh.

use super::neon_panel::{strip::runs, NeonPanel};
use super::rect::ScreenRect;
use image::RgbImage;

/// Brighter than the backdrop by this much counts as wire (backdrop ~48, wires 95-170).
const LIFT: u32 = 30;
/// Coarse cells per panel unit, and the bright share that makes a cell part of the mesh.
const CELLS_PER_UNIT: f32 = 16.0;
const CELL_FILL: f32 = 0.05;
/// Coarse rows and columns count when they hold this share of the busiest one's mesh cells.
const LINE_SHARE: f32 = 0.5;
/// Fine edges: strips across the sign, which one (sorted, lowest first) gives the density,
/// and the edge level as a share of the inside's density.
const STRIPS: usize = 8;
const RANK: usize = 3;
const EDGE: f32 = 0.2;

/// The sign's paintable area: the chain-link mesh, left of the panel and the favourites column.
pub fn find(shot: &RgbImage, panel: &NeonPanel) -> Option<ScreenRect> {
    let unit = panel.unit();
    let w = ((panel.bounds.x as f32 - 0.5 * unit).max(0.0) as usize).min(shot.width() as usize);
    let m = Mask::new(shot, w)?;
    let c = ((unit / CELLS_PER_UNIT).round() as usize).max(4);
    let (cx, cy) = coarse(&m, c)?;
    let xs = (cx.0.saturating_sub(2 * c), (cx.1 + 2 * c).min(m.w - 1));
    let (x0, x1) = edges(&profile(&m, xs, cy, true), cx.0 - xs.0, cx.1 - xs.0)?;
    let (x0, x1) = (x0 + xs.0, x1 + xs.0);
    let ys = (cy.0.saturating_sub(2 * c), (cy.1 + 2 * c).min(m.h - 1));
    let (y0, y1) = edges(&profile(&m, ys, (x0, x1), false), cy.0 - ys.0, cy.1 - ys.0)?;
    let (y0, y1) = (y0 + ys.0, y1 + ys.0);
    Some(ScreenRect { x: x0 as i32, y: y0 as i32, w: (x1 - x0 + 1) as i32, h: (y1 - y0 + 1) as i32 })
}

/// Which pixels in the screen's first `w` columns are brighter than the backdrop.
struct Mask {
    w: usize,
    h: usize,
    bits: Vec<u8>,
}

impl Mask {
    fn new(shot: &RgbImage, w: usize) -> Option<Mask> {
        let h = shot.height() as usize;
        if w < 64 || h < 64 {
            return None;
        }
        let stride = shot.width() as usize * 3;
        let raw = shot.as_raw();
        let lum = |x: usize, y: usize| {
            let i = y * stride + x * 3;
            (raw[i] as u32 + raw[i + 1] as u32 + raw[i + 2] as u32) / 3
        };
        // The backdrop fills most of the area, so its level is the median brightness.
        let mut hist = [0u32; 256];
        for y in (0..h).step_by(4) {
            (0..w).step_by(4).for_each(|x| hist[lum(x, y) as usize] += 1);
        }
        let total: u32 = hist.iter().sum();
        let mut seen = 0;
        let bg = hist.iter().position(|&n| {
            seen += n;
            2 * seen >= total
        })? as u32;
        let mut bits = Vec::with_capacity(w * h);
        for y in 0..h {
            bits.extend((0..w).map(|x| (lum(x, y) >= bg + LIFT) as u8));
        }
        Some(Mask { w, h, bits })
    }
}

/// The mesh block on a grid of `c`-pixel cells, as (first, last) pixel columns and rows.
fn coarse(m: &Mask, c: usize) -> Option<((usize, usize), (usize, usize))> {
    let (gw, gh) = (m.w / c, m.h / c);
    let mut sums = vec![0u32; gw * gh];
    for y in 0..gh * c {
        let base = (y / c) * gw;
        for (x, &b) in m.bits[y * m.w..y * m.w + gw * c].iter().enumerate() {
            sums[base + x / c] += b as u32;
        }
    }
    let need = ((CELL_FILL * (c * c) as f32) as u32).max(1);
    let mesh: Vec<bool> = sums.iter().map(|&s| s >= need).collect();
    let rows: Vec<usize> = (0..gh).map(|j| mesh[j * gw..(j + 1) * gw].iter().filter(|&&b| b).count()).collect();
    let (r0, r1) = block(&rows)?;
    let cols: Vec<usize> = (0..gw).map(|i| (r0..=r1).filter(|&j| mesh[j * gw + i]).count()).collect();
    let (q0, q1) = block(&cols)?;
    Some(((q0 * c, (q1 + 1) * c - 1), (r0 * c, (r1 + 1) * c - 1)))
}

/// The heaviest run of busy lines, bridging gaps of up to 2 lines.
fn block(counts: &[usize]) -> Option<(usize, usize)> {
    let max = *counts.iter().max()?;
    if max < 4 {
        return None;
    }
    let busy = counts.iter().map(|&n| n as f32 >= LINE_SHARE * max as f32);
    runs(busy, 2).into_iter().max_by_key(|r| counts[r.0..=r.1].iter().sum::<usize>())
}

/// Wire density at each position in `along` (columns if `cols`, else rows): the bright
/// share in each of `STRIPS` strips splitting `across`, taking the `RANK`th lowest.
fn profile(m: &Mask, along: (usize, usize), across: (usize, usize), cols: bool) -> Vec<f32> {
    let (n, span) = (along.1 - along.0 + 1, across.1 - across.0 + 1);
    let strip = |k: usize| (k - across.0) * STRIPS / span;
    let mut counts = vec![0u32; STRIPS * n];
    for y in if cols { across.0..=across.1 } else { along.0..=along.1 } {
        let row = &m.bits[y * m.w..(y + 1) * m.w];
        if cols {
            let s = strip(y) * n;
            row[along.0..=along.1].iter().enumerate().for_each(|(i, &b)| counts[s + i] += b as u32);
        } else {
            let i = y - along.0;
            (across.0..=across.1).for_each(|x| counts[strip(x) * n + i] += row[x] as u32);
        }
    }
    let size = |s: usize| (((s + 1) * span).div_ceil(STRIPS) - (s * span).div_ceil(STRIPS)).max(1) as f32;
    (0..n)
        .map(|i| {
            let mut d: [f32; STRIPS] = std::array::from_fn(|s| counts[s * n + i] as f32 / size(s));
            d.sort_by(f32::total_cmp);
            d[RANK]
        })
        .collect()
}

/// The block's edges in a density profile, starting from the coarse edges `lo`..`hi`: grow
/// outwards while the smoothed density stays at `EDGE` of the inside's median, then trim
/// back to the first and last positions at that level.
fn edges(p: &[f32], lo: usize, hi: usize) -> Option<(usize, usize)> {
    let sm: Vec<f32> = (0..p.len())
        .map(|i| {
            let (a, b) = (i.saturating_sub(2), (i + 2).min(p.len() - 1));
            p[a..=b].iter().sum::<f32>() / (b - a + 1) as f32
        })
        .collect();
    let mut inside = sm[lo..=hi].to_vec();
    inside.sort_by(f32::total_cmp);
    let t = EDGE * inside[inside.len() / 2];
    if t <= 0.0 {
        return None;
    }
    let (mut a, mut b) = (lo, hi);
    while a > 0 && sm[a - 1] >= t {
        a -= 1;
    }
    while a < b && sm[a] < t {
        a += 1;
    }
    while b + 1 < sm.len() && sm[b + 1] >= t {
        b += 1;
    }
    while b > a && sm[b] < t {
        b -= 1;
    }
    Some((a, b))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::neon_panel::{detect, tests::shot};

    /// The mesh on a fixture, within 15 px of (left, top, right, bottom).
    fn check(path: &str, want: [i32; 4]) {
        let Some(s) = shot(path) else { return };
        let r = find(&s, &detect(&s).expect("neon panel")).expect("mesh");
        let got = [r.x, r.y, r.x + r.w - 1, r.y + r.h - 1];
        assert!(got.iter().zip(want).all(|(g, w)| (g - w).abs() <= 15), "{path}: got {got:?}, want {want:?}");
    }

    #[test]
    fn neon_mesh_square_sign() {
        for f in ["capture-animated-brushes", "capture-animated-frame2", "capture-animated-dark-erase"] {
            check(&format!("docs/neon/{f}.png"), [548, 240, 1432, 1120]);
        }
    }

    #[test]
    fn neon_mesh_small_rectangle() {
        for f in ["capture-small-rect-animated", "capture-small-rect-brushes"] {
            check(&format!("docs/neon/{f}.png"), [540, 358, 1440, 882]);
        }
    }

    #[test]
    fn neon_mesh_static_square_at_2000_wide() {
        check("docs/neon/square-static-2000.png", [430, 190, 1120, 880]);
    }
}
