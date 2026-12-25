// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! The faint, wide aura around and inside a glowing shape: a few long soft rows, in the
//! largest glow colour, over the area where most pixels aren't background.

use super::Classes;
use crate::planner::Step;

/// Fraction of pixels within the (2r+1)^2 box around each pixel that are set.
fn density(set: &[bool], w: usize, h: usize, r: usize) -> Vec<f32> {
    let mut sum = vec![0u32; (w + 1) * (h + 1)];
    for y in 0..h {
        for x in 0..w {
            sum[(y + 1) * (w + 1) + x + 1] =
                u32::from(set[y * w + x]) + sum[y * (w + 1) + x + 1] + sum[(y + 1) * (w + 1) + x] - sum[y * (w + 1) + x];
        }
    }
    let mut out = vec![0.0; w * h];
    for y in 0..h {
        let (y0, y1) = (y.saturating_sub(r), (y + r + 1).min(h));
        for x in 0..w {
            let (x0, x1) = (x.saturating_sub(r), (x + r + 1).min(w));
            let s = sum[y1 * (w + 1) + x1] + sum[y0 * (w + 1) + x0] - sum[y0 * (w + 1) + x1] - sum[y1 * (w + 1) + x0];
            out[y * w + x] = s as f32 / ((y1 - y0) * (x1 - x0)) as f32;
        }
    }
    out
}

/// Soft rows of radius `r`, `r` apart (the soft falloff makes them blend evenly), over
/// the area where most pixels within `r` aren't background, ends pulled in by `r / 2`.
/// None without glow colours or such an area.
pub fn aura_step(target: &[u16], w: usize, h: usize, k: &Classes, r: f32, opacity: f32) -> Option<Step> {
    let count = |c: usize| target.iter().filter(|&&t| t as usize == c).count();
    let color = *k.glow.iter().max_by_key(|&&c| count(c))?;
    let set: Vec<bool> = target.iter().map(|&t| t as usize != k.background).collect();
    let dense = density(&set, w, h, r.round() as usize);
    let inset = (r / 2.0).round() as usize;
    let mut strokes = Vec::new();
    let mut y = (r / 2.0) as usize;
    while y < h {
        let row = &dense[y * w..(y + 1) * w];
        let mut x = 0;
        while x < w {
            if row[x] <= 0.5 {
                x += 1;
                continue;
            }
            let s = x;
            while x < w && row[x] > 0.5 {
                x += 1;
            }
            let (a, b) = (s + inset, (x - 1).saturating_sub(inset));
            let p = |x: usize| [x as f32, y as f32];
            strokes.push(if a < b { vec![p(a), p(b)] } else { vec![p((s + x - 1) / 2)] });
        }
        y += r.round().max(1.0) as usize;
    }
    (!strokes.is_empty()).then_some(Step { color, radius: r, opacity, brush: super::HALO_BRUSH, strokes })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_cover_the_dense_area_only() {
        let (w, h) = (60, 40);
        // A 30x20 block of glow colour 2 with a line colour 1 through it, on background 0.
        let target: Vec<u16> =
            (0..w * h).map(|i| if (10..40).contains(&(i % w)) && (10..30).contains(&(i / w)) { 1 + u16::from(i / w != 20) } else { 0 }).collect();
        let k = Classes { background: 0, glow: vec![2], lines: vec![1] };
        let s = aura_step(&target, w, h, &k, 4.0, 0.3).unwrap();
        assert_eq!((s.color, s.brush), (2, crate::glow::HALO_BRUSH));
        for st in &s.strokes {
            assert!(st.iter().all(|p| (8.0..=41.0).contains(&p[0]) && (8.0..=31.0).contains(&p[1])), "{st:?}");
        }
        assert!(s.strokes.len() >= 4, "{:?}", s.strokes);
        assert!(aura_step(&target, w, h, &Classes { glow: vec![], ..k }, 4.0, 0.3).is_none());
    }
}
