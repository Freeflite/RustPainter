// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! Fitting the source image to the canvas.

use crate::color::Rgb;
use image::imageops::{self, FilterType};
use image::RgbImage;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fit {
    /// Fit the whole image inside the canvas; pad with the image's border color.
    Contain,
    /// Fill the canvas, cropping what doesn't fit.
    Cover,
    /// Stretch to the canvas size.
    Stretch,
}

/// How pixels are resampled when the image is scaled to the canvas.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Resample {
    /// Smooth (Lanczos): best for photos and drawings.
    Smooth,
    /// Nearest neighbour: keeps pixel art's pixels crisp, unblended squares.
    Nearest,
}

pub fn fit_to_canvas(img: &RgbImage, w: u32, h: u32, fit: Fit, resample: Resample) -> RgbImage {
    let (iw, ih) = img.dimensions();
    let filter = match resample {
        Resample::Smooth => FilterType::Lanczos3,
        Resample::Nearest => FilterType::Nearest,
    };
    match fit {
        Fit::Stretch => imageops::resize(img, w, h, filter),
        Fit::Contain => {
            let s = (w as f32 / iw as f32).min(h as f32 / ih as f32);
            let nw = ((iw as f32 * s).round() as u32).clamp(1, w);
            let nh = ((ih as f32 * s).round() as u32).clamp(1, h);
            let small = imageops::resize(img, nw, nh, filter);
            let mut out = RgbImage::from_pixel(w, h, image::Rgb(border_color(img)));
            imageops::overlay(&mut out, &small, ((w - nw) / 2) as i64, ((h - nh) / 2) as i64);
            out
        }
        Fit::Cover => {
            let s = (w as f32 / iw as f32).max(h as f32 / ih as f32);
            let nw = ((iw as f32 * s).round() as u32).max(w);
            let nh = ((ih as f32 * s).round() as u32).max(h);
            let big = imageops::resize(img, nw, nh, filter);
            imageops::crop_imm(&big, (nw - w) / 2, (nh - h) / 2, w, h).to_image()
        }
    }
}

/// Per-channel median of the image's outermost pixels.
#[allow(clippy::needless_range_loop)]
fn border_color(img: &RgbImage) -> Rgb {
    let (w, h) = img.dimensions();
    let mut ch: [Vec<u8>; 3] = Default::default();
    for (x, y, p) in img.enumerate_pixels() {
        if x == 0 || y == 0 || x == w - 1 || y == h - 1 {
            for c in 0..3 {
                ch[c].push(p.0[c]);
            }
        }
    }
    let mut out = [0u8; 3];
    for c in 0..3 {
        ch[c].sort_unstable();
        out[c] = ch[c][ch[c].len() / 2];
    }
    out
}

/// 3x3 median filter, per channel. Removes single-pixel noise.
pub fn median3(img: &RgbImage) -> RgbImage {
    let (w, h) = img.dimensions();
    let mut out = img.clone();
    for y in 0..h {
        for x in 0..w {
            let mut v = [[0u8; 9]; 3];
            let mut n = 0;
            for dy in -1i64..=1 {
                for dx in -1i64..=1 {
                    let xx = (x as i64 + dx).clamp(0, w as i64 - 1) as u32;
                    let yy = (y as i64 + dy).clamp(0, h as i64 - 1) as u32;
                    let p = img.get_pixel(xx, yy).0;
                    for c in 0..3 {
                        v[c][n] = p[c];
                    }
                    n += 1;
                }
            }
            let mut q = [0u8; 3];
            for c in 0..3 {
                v[c].sort_unstable();
                q[c] = v[c][4];
            }
            out.put_pixel(x, y, image::Rgb(q));
        }
    }
    out
}
