// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! How well glazes can win back a colour merged into another: is it a shade a glaze of
//! some palette colour makes over its new colour, and do its pixels form broad areas a
//! glaze can cover (coherence), rather than thin lines and specks.

use crate::color::{dist2, oklab, Lab, Rgb};

/// Share of a coherent colour's merge error that glazes are expected to win back.
pub const RECOVERABLE: f32 = 0.7;
/// Half-width of the window coherence is measured over (pixels).
const WINDOW: usize = 4;

/// Per palette colour: the mean share of its own colour in the (2 WINDOW + 1)^2 window
/// around each of its pixels (1 = one big blob, low = thin lines and specks).
pub fn coherence(target: &[u16], w: usize, h: usize, ncol: usize) -> Vec<f32> {
    let mut out = vec![0.0f64; ncol];
    let mut count = vec![0usize; ncol];
    let mut sum = vec![0u32; (w + 1) * (h + 1)];
    for c in 0..ncol {
        for y in 0..h {
            let mut row = 0u32;
            for x in 0..w {
                row += u32::from(target[y * w + x] as usize == c);
                sum[(y + 1) * (w + 1) + x + 1] = sum[y * (w + 1) + x + 1] + row;
            }
        }
        for (i, _) in target.iter().enumerate().filter(|&(_, &t)| t as usize == c) {
            let (x, y) = (i % w, i / w);
            let (x0, x1, y0, y1) = (x.saturating_sub(WINDOW), (x + WINDOW + 1).min(w), y.saturating_sub(WINDOW), (y + WINDOW + 1).min(h));
            let s = sum[y1 * (w + 1) + x1] + sum[y0 * (w + 1) + x0] - sum[y0 * (w + 1) + x1] - sum[y1 * (w + 1) + x0];
            out[c] += s as f64 / ((x1 - x0) * (y1 - y0)) as f64;
            count[c] += 1;
        }
    }
    out.iter().zip(count).map(|(&s, n)| (s / n.max(1) as f64) as f32).collect()
}

/// `[m * n + t]`: Oklab distance from colour `m` to the nearest colour that a glaze of
/// some other palette colour at alpha up to `max_alpha` makes over colour `t` (mixed in
/// sRGB, as the renderer composites), or to `t` itself if that is nearer.
pub fn shade_table(palette: &[Rgb], max_alpha: f32) -> Vec<f32> {
    let n = palette.len();
    let labs: Vec<Lab> = palette.iter().map(|&c| oklab(c)).collect();
    let steps = (max_alpha / 0.05).ceil().max(1.0) as usize;
    let mut out = vec![0.0; n * n];
    for t in 0..n {
        // Every glaze mix over t: (glaze colour, Oklab).
        let mixes: Vec<(usize, Lab)> = (0..n)
            .filter(|&g| g != t)
            .flat_map(|g| {
                (1..=steps).map(move |k| {
                    let a = max_alpha * k as f32 / steps as f32;
                    (g, oklab([0, 1, 2].map(|ch| (palette[t][ch] as f32 + a * (palette[g][ch] as f32 - palette[t][ch] as f32)).round() as u8)))
                })
            })
            .collect();
        for m in 0..n {
            let direct = dist2(labs[m], labs[t]);
            let best = mixes.iter().filter(|&&(g, _)| g != m).map(|&(_, l)| dist2(labs[m], l)).fold(direct, f32::min);
            out[m * n + t] = best.sqrt();
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dim_shades_are_glaze_mixes_other_hues_are_not() {
        // Black, bright green, a dim green (black + ~20% green), cyan.
        let pal: Vec<Rgb> = vec![[0, 0, 0], [180, 230, 50], [36, 46, 10], [30, 175, 170]];
        let s = shade_table(&pal, 0.45);
        let at = |m: usize, t: usize| s[m * 4 + t];
        assert!(at(2, 0) < 0.01, "dim green over black: {}", at(2, 0));
        assert!(at(3, 1) > 0.1, "cyan from green: {}", at(3, 1));
        assert!(at(3, 1) <= dist2(oklab(pal[3]), oklab(pal[1])).sqrt());
    }

    #[test]
    fn blobs_are_coherent_lines_are_not() {
        let (w, h) = (20, 20);
        // Colour 1: a 12x12 block; colour 2: a one-pixel line; colour 0: the rest.
        let target: Vec<u16> = (0..w * h)
            .map(|i| match (i % w, i / w) {
                (x, y) if (2..14).contains(&x) && (2..14).contains(&y) => 1,
                (_, 17) => 2,
                _ => 0,
            })
            .collect();
        let k = coherence(&target, w, h, 3);
        assert!(k[1] > 0.6 && k[2] < 0.2, "{k:?}");
    }
}
