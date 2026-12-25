// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! How different a painting looks from its source, the way you see a sign from a step
//! back: both are blurred a little (a speck or a dither pattern blends into its
//! neighbours, as it does for the eye), compared in Oklab, plus a smaller share of the
//! pixel-by-pixel difference so crisp edges still count.
//!
//! A speck that barely changes the blurred picture isn't worth a stroke, and a
//! translucent glaze that gets a speckled area's overall tone right scores as well as
//! painting every speck.

use crate::color::{dist2, oklab, Lab, Rgb};
use crate::sim::Px;
use image::RgbImage;

/// Blur radius (Gaussian sigma, canvas cells) of the step-back view.
pub const SIGMA: f32 = 1.0;
/// Weight of the pixel-by-pixel difference next to the blurred one.
pub const SHARP: f32 = 0.25;

/// A normalized 1-D Gaussian, applied along rows then columns. Near the canvas edge the
/// weights that fall outside are dropped and the rest rescaled.
#[derive(Debug, Clone)]
pub struct Blur {
    pub r: usize,
    /// Weights for offsets -r..=r.
    pub k: Vec<f32>,
    w: usize,
    h: usize,
    /// 1 / (sum of in-bounds weights) per column and per row.
    nx: Vec<f32>,
    ny: Vec<f32>,
}

impl Blur {
    pub fn new(w: usize, h: usize, sigma: f32) -> Self {
        let r = (3.0 * sigma).ceil().max(1.0) as usize;
        let mut k: Vec<f32> = (0..=2 * r).map(|i| (-((i as f32 - r as f32).powi(2)) / (2.0 * sigma * sigma)).exp()).collect();
        let sum: f32 = k.iter().sum();
        k.iter_mut().for_each(|v| *v /= sum);
        let norm = |n: usize| -> Vec<f32> {
            (0..n)
                .map(|x| {
                    let s: f32 = (0..=2 * r).filter(|&i| (x + i).checked_sub(r).is_some_and(|j| j < n)).map(|i| k[i]).sum();
                    1.0 / s
                })
                .collect()
        };
        Self { nx: norm(w), ny: norm(h), r, k, w, h }
    }

    /// Weight pixel (x+dx, y+dy) has in the blurred value at (x, y), for |dx|, |dy| <= r.
    pub fn weight(&self, x: usize, y: usize, dx: i64, dy: i64) -> f32 {
        let r = self.r as i64;
        self.k[(dx + r) as usize] * self.k[(dy + r) as usize] * self.nx[x] * self.ny[y]
    }

    /// The whole image blurred.
    pub fn apply(&self, px: &[Px]) -> Vec<Px> {
        let mut out = vec![[0.0; 3]; px.len()];
        self.apply_rect(px, &mut out, (0, 0, self.w, self.h));
        out
    }

    /// Recomputes `out` (the blurred `px`) inside the rectangle x0..x1, y0..y1.
    pub fn apply_rect(&self, px: &[Px], out: &mut [Px], (x0, y0, x1, y1): (usize, usize, usize, usize)) {
        let (w, h, r) = (self.w, self.h, self.r);
        let (ty0, ty1) = (y0.saturating_sub(r), (y1 + r).min(h));
        let cols = x1 - x0;
        let mut tmp = vec![[0.0f32; 3]; cols * (ty1 - ty0)];
        for y in ty0..ty1 {
            for x in x0..x1 {
                let mut acc = [0.0; 3];
                for (i, &kw) in self.k.iter().enumerate() {
                    let Some(sx) = (x + i).checked_sub(r).filter(|&sx| sx < w) else { continue };
                    let p = px[y * w + sx];
                    (0..3).for_each(|c| acc[c] += kw * p[c]);
                }
                tmp[(y - ty0) * cols + x - x0] = acc.map(|v| v * self.nx[x]);
            }
        }
        for y in y0..y1 {
            for x in x0..x1 {
                let mut acc = [0.0; 3];
                for (i, &kw) in self.k.iter().enumerate() {
                    let Some(sy) = (y + i).checked_sub(r).filter(|&sy| sy < h) else { continue };
                    let p = tmp[(sy - ty0) * cols + x - x0];
                    (0..3).for_each(|c| acc[c] += kw * p[c]);
                }
                out[y * w + x] = acc.map(|v| v * self.ny[y]);
            }
        }
    }
}

pub fn to_u8(p: Px) -> Rgb {
    p.map(|v| v.round().clamp(0.0, 255.0) as u8)
}

pub fn lab(p: Px) -> Lab {
    oklab(to_u8(p))
}

/// Oklab distance between two colours.
pub fn dist(a: Lab, b: Lab) -> f32 {
    dist2(a, b).sqrt()
}

/// One pixel's contribution: blurred difference plus the share of the sharp one.
pub fn pixel_error(blurred: f32, sharp: f32) -> f32 {
    blurred + SHARP * sharp
}

/// Mean step-back difference between a simulated result and the canvas-sized source.
pub fn mean_error(result: &[Px], source: &RgbImage) -> f32 {
    let (w, h) = (source.width() as usize, source.height() as usize);
    let src: Vec<Px> = source.pixels().map(|p| p.0.map(f32::from)).collect();
    let blur = Blur::new(w, h, SIGMA);
    let (bres, bsrc) = (blur.apply(result), blur.apply(&src));
    let sum: f64 = (0..w * h)
        .map(|i| pixel_error(dist(lab(bres[i]), lab(bsrc[i])), dist(lab(result[i]), lab(src[i]))) as f64)
        .sum();
    (sum / (w * h).max(1) as f64) as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_checkerboard_looks_like_its_average() {
        let (w, h) = (24u32, 24u32);
        let checker = RgbImage::from_fn(w, h, |x, y| image::Rgb(if (x + y) % 2 == 0 { [40, 40, 40] } else { [200, 200, 200] }));
        let flat = |v: f32| vec![[v; 3]; (w * h) as usize];
        // The average grey looks much closer than either of the two colours.
        let avg = mean_error(&flat(120.0), &checker);
        assert!(avg < mean_error(&flat(40.0), &checker) * 0.6, "{avg}");
        assert!(avg < mean_error(&flat(200.0), &checker) * 0.6);
    }

    #[test]
    fn blurring_part_of_an_image_matches_blurring_all_of_it() {
        let (w, h) = (20, 14);
        let px: Vec<Px> = (0..w * h).map(|i| [(i * 37 % 255) as f32, (i * 11 % 255) as f32, 9.0]).collect();
        let b = Blur::new(w, h, SIGMA);
        let all = b.apply(&px);
        let mut part = vec![[0.0; 3]; w * h];
        b.apply_rect(&px, &mut part, (3, 2, 11, 9));
        for y in 2..9 {
            for x in 3..11 {
                let (p, q) = (part[y * w + x], all[y * w + x]);
                assert!((0..3).all(|c| (p[c] - q[c]).abs() < 1e-3));
            }
        }
        // Weights near a corner sum to one.
        let r = b.r as i64;
        let s: f32 = (-r..=r).flat_map(|dy| (-r..=r).map(move |dx| (dx, dy))).filter(|&(dx, dy)| dx >= 0 && dy >= 0).map(|(dx, dy)| b.weight(0, 0, dx, dy)).sum();
        assert!((s - 1.0).abs() < 1e-4, "{s}");
    }
}
