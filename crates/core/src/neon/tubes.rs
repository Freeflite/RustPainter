// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! Tubes: lettering and line art traced on the picture at full size, so every line
//! becomes one smooth centre line painted as a single drag, like a bent neon tube. On the
//! coarse cell grid a letter's strokes are only a cell or two wide, and filling them
//! leaves lumpy, broken shapes.
//!
//! For each colour: pick the brush whose width best matches how thick the lines are, keep
//! only a tube-wide band along the edge of anything wider (so wide shapes become their
//! outline), thin that to centre lines, then tidy the pieces (`tube_joins`) and move them
//! onto the grid.

use super::tube_joins;
use crate::edt::dist_sq;
use crate::geom::{simplify, Pt, Tip};
use crate::glow::skeleton::{thin, trace};

/// One colour's tubes: the brush size and the centre lines, in grid cells.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Tubes {
    pub color: usize,
    pub size: usize,
    pub strokes: Vec<Vec<Pt>>,
}

/// A full-size frame: palette index per pixel (`off` where nothing is lit).
pub(super) struct Frame<'a> {
    pub index: &'a [u16],
    pub w: usize,
    pub h: usize,
}

/// The frame's tubes on a `gw` x `gh` grid with brush `radii` (in cells). `sizes`: the
/// brush size for each colour where already chosen (so every frame of an animation uses
/// the same tubes); the others are picked from the lines' thickness.
pub(super) fn trace_frame(f: &Frame, off: u16, gw: usize, gh: usize, radii: &[f32; 4], sizes: &[Option<usize>]) -> Vec<Tubes> {
    let (sx, sy) = (f.w as f32 / gw as f32, f.h as f32 / gh as f32);
    let px_per_cell = (sx + sy) / 2.0;
    let diam: Vec<f32> = radii.iter().map(|r| 2.0 * r * px_per_cell).collect();
    let mut out = Vec::new();
    // Specks under a quarter of the smallest dab would only paint as blobs.
    let speck = (0.25 * std::f32::consts::PI * (diam[0] / 2.0).powi(2)) as usize;
    for color in 0..off as usize {
        let mut mask: Vec<bool> = f.index.iter().map(|&i| i as usize == color).collect();
        drop_specks(&mut mask, f.w, f.h, speck);
        if !mask.contains(&true) {
            continue;
        }
        let outside: Vec<bool> = mask.iter().map(|&m| !m).collect();
        let depth: Vec<f32> = dist_sq(&outside, f.w, f.h, Tip::Round).into_iter().map(f32::sqrt).collect();
        let skel = thin(&mask, f.w, f.h);
        let size = sizes.get(color).copied().flatten().unwrap_or_else(|| pick_size(&skel, &depth, &diam));
        // Anything deeper than a tube is a wide shape: keep a tube-wide band along its edge.
        let band: Vec<bool> = mask.iter().zip(&depth).map(|(&m, &d)| m && d <= diam[size]).collect();
        let skel = if band == mask { skel } else { thin(&band, f.w, f.h) };
        let paths = tube_joins::tidy(trace(&skel, f.w, f.h), diam[size]);
        let tol = 0.35 * px_per_cell;
        let strokes = paths.iter().map(|p| simplify(p, tol).iter().map(|q| [q[0] / sx, q[1] / sy]).collect()).collect();
        out.push(Tubes { color, size, strokes });
    }
    out
}

/// Clears every patch of `mask` smaller than `min` pixels (8-connected).
fn drop_specks(mask: &mut [bool], w: usize, h: usize, min: usize) {
    let mut seen = vec![false; mask.len()];
    let mut patch = Vec::new();
    for s in 0..mask.len() {
        if !mask[s] || seen[s] {
            continue;
        }
        patch.clear();
        let mut todo = vec![s];
        seen[s] = true;
        while let Some(i) = todo.pop() {
            patch.push(i);
            let (x, y) = ((i % w) as i64, (i / w) as i64);
            for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)] {
                let (nx, ny) = (x + dx, y + dy);
                if nx >= 0 && ny >= 0 && nx < w as i64 && ny < h as i64 {
                    let j = ny as usize * w + nx as usize;
                    if mask[j] && !seen[j] {
                        seen[j] = true;
                        todo.push(j);
                    }
                }
            }
        }
        if patch.len() < min {
            patch.iter().for_each(|&i| mask[i] = false);
        }
    }
}

/// The biggest brush no wider than the lines (their median thickness, a little
/// generously), or the smallest.
fn pick_size(skel: &[bool], depth: &[f32], diam: &[f32]) -> usize {
    let mut thick: Vec<f32> = skel.iter().zip(depth).filter(|(&s, _)| s).map(|(_, &d)| 2.0 * d).collect();
    if thick.is_empty() {
        return 0;
    }
    let mid = thick.len() / 2;
    thick.select_nth_unstable_by(mid, f32::total_cmp);
    let t = thick[mid] * 1.2;
    (0..diam.len()).rev().find(|&s| diam[s] <= t).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame_with(w: usize, h: usize, lit: impl Fn(usize, usize) -> bool) -> Vec<u16> {
        (0..w * h).map(|i| if lit(i % w, i / w) { 0 } else { 1 }).collect()
    }

    #[test]
    fn a_thin_bar_is_one_tube_with_the_smallest_brush() {
        let (w, h) = (400, 100);
        let index = frame_with(w, h, |x, y| (40..360).contains(&x) && (45..55).contains(&y));
        let t = trace_frame(&Frame { index: &index, w, h }, 1, 100, 25, &[2.0, 2.7, 3.9, 5.8], &[]);
        assert_eq!(t.len(), 1);
        assert_eq!(t[0].size, 0);
        assert_eq!(t[0].strokes.len(), 1, "{:?}", t[0].strokes);
        let s = &t[0].strokes[0];
        let (x0, x1) = (s[0][0].min(s[s.len() - 1][0]), s[0][0].max(s[s.len() - 1][0]));
        assert!(x0 < 13.0 && x1 > 87.0, "{s:?}");
    }

    #[test]
    fn a_thick_bar_gets_a_bigger_brush_and_a_wide_box_its_outline() {
        let (w, h) = (400, 200);
        // 4 px per cell: radii 2..5.8 cells are 16..46 px wide; the bar is 32 px thick.
        let bar = frame_with(w, h, |x, y| (40..360).contains(&x) && (84..116).contains(&y));
        let t = trace_frame(&Frame { index: &bar, w, h }, 1, 100, 50, &[2.0, 2.7, 3.9, 5.8], &[]);
        assert!(t[0].size >= 2, "{}", t[0].size);
        // A 200 x 120 box is far wider than any brush: its tube runs round the edge.
        let boxed = frame_with(w, h, |x, y| (100..300).contains(&x) && (40..160).contains(&y));
        let t = trace_frame(&Frame { index: &boxed, w, h }, 1, 100, 50, &[2.0, 2.7, 3.9, 5.8], &[]);
        let pts: Vec<&Pt> = t[0].strokes.iter().flatten().collect();
        assert!(pts.iter().all(|p| p[0] < 34.0 || p[0] > 66.0 || p[1] < 19.0 || p[1] > 31.0), "nothing in the middle");
    }
}
