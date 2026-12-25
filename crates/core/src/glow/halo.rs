// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! Measures how each line colour's halo fades with distance in the source image.

use crate::color::Rgb;
use crate::edt::edt_sq;
use image::RgbImage;

/// The halo around one line colour, as the alpha of that colour over the background.
#[derive(Debug, Clone)]
pub struct Halo {
    pub color: usize,
    /// `alpha[d]`: mean glow strength of pixels `d` px outside the line (index 0 unused).
    pub alpha: Vec<f32>,
    /// `weight[d]`: how many pixels were measured at distance `d`.
    pub weight: Vec<f32>,
    /// Mean strength beyond `reach`: background texture, not halo.
    pub floor: f32,
}

/// How much of colour `c` over `bg` the pixel `s` shows (least squares in RGB, 0-1).
pub fn coverage(s: Rgb, c: Rgb, bg: Rgb) -> f32 {
    let (mut num, mut den) = (0.0, 0.0);
    for k in 0..3 {
        let d = c[k] as f32 - bg[k] as f32;
        num += (s[k] as f32 - bg[k] as f32) * d;
        den += d * d;
    }
    if den > 0.0 {
        (num / den).clamp(0.0, 1.0)
    } else {
        0.0
    }
}

/// Halo profiles out to `reach` px for each colour in `lines`. Every pixel that isn't a
/// line pixel counts toward its nearest line colour only.
pub fn measure(source: &RgbImage, target: &[u16], palette: &[Rgb], bg: usize, lines: &[usize], reach: usize) -> Vec<Halo> {
    let (w, h) = (source.width() as usize, source.height() as usize);
    let dists: Vec<Vec<f32>> = lines
        .iter()
        .map(|&c| {
            let mask: Vec<bool> = target.iter().map(|&t| t as usize == c).collect();
            edt_sq(&mask, w, h)
        })
        .collect();
    let mut halos: Vec<Halo> =
        lines.iter().map(|&c| Halo { color: c, alpha: vec![0.0; reach + 1], weight: vec![0.0; reach + 1], floor: 0.0 }).collect();
    let mut far = vec![(0.0f32, 0.0f32); lines.len()];
    for (i, p) in source.pixels().enumerate() {
        let Some((k, d2)) = dists.iter().map(|d| d[i]).enumerate().min_by(|a, b| a.1.total_cmp(&b.1)) else { return halos };
        let d = d2.sqrt().round() as usize;
        let hk = &mut halos[k];
        let a = coverage(p.0, palette[hk.color], palette[bg]);
        if d > reach {
            far[k].0 += a;
            far[k].1 += 1.0;
        } else if d > 0 {
            hk.alpha[d] += a;
            hk.weight[d] += 1.0;
        }
    }
    for (hk, f) in halos.iter_mut().zip(far) {
        for (a, &n) in hk.alpha.iter_mut().zip(&hk.weight) {
            *a /= n.max(1.0);
        }
        hk.floor = f.0 / f.1.max(1.0);
    }
    halos
}
