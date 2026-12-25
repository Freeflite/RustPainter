// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! Comparing a simulated result with the target or the source image.

use super::{to_u8, Px};
use crate::color::{dist2, oklab, Rgb};
use image::RgbImage;

/// Pixels whose simulated color is visibly different from the target color.
pub fn mismatches(px: &[Px], target: &[u16], palette: &[Rgb]) -> Vec<bool> {
    px.iter().zip(target).map(|(&p, &t)| dist2(oklab(to_u8(p)), oklab(palette[t as usize])) > 0.02 * 0.02).collect()
}

/// Mean Oklab distance between the simulated result and the (canvas-sized) source image.
pub fn mean_error(result: &[Px], source: &RgbImage) -> f32 {
    let sum: f64 = result.iter().zip(source.pixels()).map(|(&p, s)| dist2(oklab(to_u8(p)), oklab(s.0)).sqrt() as f64).sum();
    (sum / result.len().max(1) as f64) as f32
}

/// The simulated result, dimmed, with mismatched pixels in magenta.
pub fn diff_image(w: usize, h: usize, px: &[Px], miss: &[bool]) -> RgbImage {
    let mut img = RgbImage::new(w as u32, h as u32);
    for (i, &p) in px.iter().enumerate() {
        let c = if miss[i] { [255, 0, 255] } else { to_u8([p[0] * 0.35, p[1] * 0.35, p[2] * 0.35]) };
        img.put_pixel((i % w) as u32, (i / w) as u32, image::Rgb(c));
    }
    img
}
