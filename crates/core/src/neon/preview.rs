// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! Preview: how a frame looks lit. Each cell is `scale` px wide and `scale * stretch` px
//! tall; lit colours sit over the editor's dark backdrop, with a soft glow (a blurred
//! copy of the lit colours) added on top.

use super::NeonPlan;
use image::{imageops, Rgb, Rgb32FImage, RgbImage};

/// The editor's backdrop behind an unlit sign.
const BACKDROP: [u8; 3] = [40, 44, 44];
/// Glow blur (sigma), in cells.
const GLOW_CELLS: f32 = 1.2;
/// How strongly the glow adds on.
const GLOW_GAIN: f32 = 0.7;

pub(super) fn render(plan: &NeonPlan, frame: usize, stretch: f32, scale: u32) -> RgbImage {
    let scale = scale.max(1);
    let stretch = if stretch.is_finite() && stretch > 0.0 { stretch } else { 1.0 };
    let (w, h) = (plan.width, plan.height);
    let cell_h = scale as f32 * stretch;
    let ow = (w as u32 * scale).max(1);
    let oh = ((h as f32 * cell_h).round() as u32).max(1);
    let result = match plan.frames.get(frame) {
        Some(f) if w > 0 && h > 0 && f.result.len() == w * h => &f.result,
        _ => return RgbImage::from_pixel(ow, oh, Rgb(BACKDROP)),
    };
    let cell = |x: u32, y: u32| {
        let (cx, cy) = (((x / scale) as usize).min(w - 1), ((y as f32 / cell_h) as usize).min(h - 1));
        result[cy * w + cx]
    };
    let mut lit = Rgb32FImage::new(ow, oh);
    for (x, y, p) in lit.enumerate_pixels_mut() {
        if let Some(c) = cell(x, y) {
            *p = Rgb(c.map(|v| v as f32 / 255.0));
        }
    }
    let glow = imageops::blur(&lit, GLOW_CELLS * scale as f32);
    let mut out = RgbImage::new(ow, oh);
    for (x, y, p) in out.enumerate_pixels_mut() {
        let base = cell(x, y).unwrap_or(BACKDROP);
        let g = glow.get_pixel(x, y).0;
        *p = Rgb(std::array::from_fn(|k| (base[k] as f32 + g[k] * 255.0 * GLOW_GAIN).round().clamp(0.0, 255.0) as u8));
    }
    out
}
