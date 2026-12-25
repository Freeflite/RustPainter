// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! The target the hard-brush planner gets in glow mode: glow-colour pixels become
//! background (the soft passes paint the halo), except thin dim lines such as dim
//! outlines and glitch streaks, which stay crisp.

use super::Classes;
use crate::color::{oklab, Rgb};
use crate::edt::edt_sq;

/// Thinnest side of a dim line that still counts as a line, in pixels.
const MAX_WIDTH: i64 = 3;
/// Dim pixels this close to a line colour are its halo (its end caps look like ridges).
const NEAR_LINE: f32 = 2.0;

/// Whether pixel `i` is on a thin ridge: in some direction, the first other colour on
/// both sides (within `MAX_WIDTH` px) has less `contrast` with the background. Halo
/// pixels always have a stronger line on one side, or run on wider than a line.
fn is_ridge(i: usize, w: usize, h: usize, idx: &[u16], contrast: &[f32]) -> bool {
    let (c, x, y) = (idx[i], (i % w) as i64, (i / w) as i64);
    let side = |dx: i64, dy: i64| {
        (1..=MAX_WIDTH).find_map(|k| {
            let (nx, ny) = (x + dx * k, y + dy * k);
            if nx < 0 || ny < 0 || nx >= w as i64 || ny >= h as i64 {
                return Some(None);
            }
            let t = idx[ny as usize * w + nx as usize];
            (t != c).then_some(Some(contrast[t as usize]))
        })?
    };
    [(1, 0), (0, 1), (1, 1), (1, -1)].iter().any(|&(dx, dy)| match (side(dx, dy), side(-dx, -dy)) {
        (Some(a), Some(b)) => a < contrast[c as usize] && b < contrast[c as usize],
        _ => false,
    })
}

/// Same-colour 8-connected groups of the `keep` pixels with fewer than `min_px`
/// pixels are dropped.
fn drop_small(keep: &mut [bool], idx: &[u16], w: usize, h: usize, min_px: usize) {
    let mut seen = vec![false; keep.len()];
    let (mut stack, mut comp) = (Vec::new(), Vec::new());
    for s in 0..keep.len() {
        if !keep[s] || seen[s] {
            continue;
        }
        comp.clear();
        stack.push(s);
        seen[s] = true;
        while let Some(i) = stack.pop() {
            comp.push(i);
            let (x, y) = ((i % w) as i64, (i / w) as i64);
            for (dx, dy) in [(-1, -1), (0, -1), (1, -1), (-1, 0), (1, 0), (-1, 1), (0, 1), (1, 1)] {
                let (nx, ny) = (x + dx, y + dy);
                if nx < 0 || ny < 0 || nx >= w as i64 || ny >= h as i64 {
                    continue;
                }
                let j = ny as usize * w + nx as usize;
                if keep[j] && !seen[j] && idx[j] == idx[i] {
                    seen[j] = true;
                    stack.push(j);
                }
            }
        }
        if comp.len() < min_px {
            for &i in &comp {
                keep[i] = false;
            }
        }
    }
}

/// Glow-colour pixels become background, except ridge pieces of at least `min_px`
/// pixels in glow colours at least `keep_lightness` (Oklab L) from the background's,
/// more than `NEAR_LINE` px from line colours.
pub fn remap(target: &[u16], w: usize, h: usize, palette: &[Rgb], k: &Classes, keep_lightness: f32, min_px: usize) -> Vec<u16> {
    let lb = oklab(palette[k.background])[0];
    let contrast: Vec<f32> = palette.iter().map(|&c| (oklab(c)[0] - lb).abs()).collect();
    let keepable: Vec<bool> = (0..palette.len()).map(|c| k.glow.contains(&c) && contrast[c] >= keep_lightness).collect();
    let lines: Vec<bool> = target.iter().map(|&t| k.lines.contains(&(t as usize))).collect();
    let near = edt_sq(&lines, w, h);
    let mut keep: Vec<bool> = (0..w * h)
        .map(|i| keepable[target[i] as usize] && near[i] > NEAR_LINE * NEAR_LINE && is_ridge(i, w, h, target, &contrast))
        .collect();
    drop_small(&mut keep, target, w, h, min_px);
    let bg = k.background as u16;
    (0..w * h).map(|i| if k.glow.contains(&(target[i] as usize)) && !keep[i] { bg } else { target[i] }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn halo_goes_dim_line_stays() {
        // Rows: bright line (1), halo (2), black (0) ... and a separate dim line (2) on black.
        let (w, h) = (12, 9);
        let rows = [0, 1, 2, 2, 0, 0, 2, 0, 0];
        let target: Vec<u16> = (0..w * h).map(|i| rows[i / w]).collect();
        let pal: Vec<Rgb> = vec![[0, 0, 0], [0xB0, 0xDE, 0x23], [0x2F, 0x44, 0x20]];
        let k = Classes { background: 0, glow: vec![2], lines: vec![1] };
        let out = remap(&target, w, h, &pal, &k, 0.2, 6);
        let row = |y: usize| out[y * w..(y + 1) * w].to_vec();
        assert_eq!(row(1), vec![1; w]);
        assert_eq!(row(2), vec![0; w], "halo next to the line goes");
        assert_eq!(row(3), vec![0; w]);
        assert_eq!(row(6), vec![2; w], "thin dim line stays");
        // Too dark to keep, or too short: background.
        assert!(remap(&target, w, h, &pal, &k, 0.5, 6).iter().all(|&t| t != 2));
        assert!(remap(&target, w, h, &pal, &k, 0.2, 13).iter().all(|&t| t != 2));
    }
}
