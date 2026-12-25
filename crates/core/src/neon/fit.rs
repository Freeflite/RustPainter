// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! Fitting a picture to the sign: letterboxed to the sign's shape on screen, then
//! resampled onto the cell grid (which may squash it, undoing stretched cells). Colours
//! are resampled premultiplied by alpha, so transparent pixels don't bleed dark fringes
//! into the picture's edges.

use image::imageops::{self, FilterType};
use image::{Rgba, RgbaImage};

/// The picture letterboxed into a canvas of `aspect` (width / height), transparent around
/// it, resampled to exactly `w` x `h` cells.
pub(super) fn fit(img: &RgbaImage, w: usize, h: usize, aspect: f32) -> RgbaImage {
    let (w32, h32) = (w as u32, h as u32);
    let mut out = RgbaImage::new(w32, h32);
    let (iw, ih) = img.dimensions();
    if w == 0 || h == 0 || iw == 0 || ih == 0 {
        return out;
    }
    let aspect = if aspect.is_finite() && aspect > 0.0 { aspect } else { w as f32 / h as f32 };
    let pic = iw as f32 / ih as f32;
    // The share of the canvas's width and height the picture covers.
    let (fw, fh) = if pic > aspect { (1.0, aspect / pic) } else { (pic / aspect, 1.0) };
    let pw = ((fw * w as f32).round() as u32).clamp(1, w32);
    let ph = ((fh * h as f32).round() as u32).clamp(1, h32);
    let shrink = (iw as f32 / pw as f32).max(ih as f32 / ph as f32);
    let thick = super::thin_lines::keep(img, shrink);
    let small = resize_premultiplied(thick.as_ref().unwrap_or(img), pw, ph);
    imageops::replace(&mut out, &small, ((w32 - pw) / 2) as i64, ((h32 - ph) / 2) as i64);
    out
}

/// Resizes with colours weighted by alpha (area-averaging when shrinking, no ringing).
fn resize_premultiplied(img: &RgbaImage, w: u32, h: u32) -> RgbaImage {
    let mut pre = img.clone();
    for p in pre.pixels_mut() {
        let a = p[3] as u32;
        for k in 0..3 {
            p[k] = ((p[k] as u32 * a + 127) / 255) as u8;
        }
    }
    let mut small = imageops::resize(&pre, w, h, FilterType::Triangle);
    for p in small.pixels_mut() {
        let a = p[3] as u32;
        *p = if a == 0 {
            Rgba([0, 0, 0, 0])
        } else {
            let un = |v: u8| ((v as u32 * 255 + a / 2) / a).min(255) as u8;
            Rgba([un(p[0]), un(p[1]), un(p[2]), p[3]])
        };
    }
    small
}
