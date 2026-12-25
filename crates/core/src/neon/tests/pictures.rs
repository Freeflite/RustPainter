// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! Test pictures drawn straight onto a grid, and small checks on plan results.

use crate::neon::{NeonBrushes, NeonPlan, NeonTool};
use image::{Rgba, RgbaImage};

/// Typical neon brush radii on a ~240-cell grid.
pub const BRUSHES: NeonBrushes = NeonBrushes { radii: [2.0, 2.7, 3.9, 5.8] };

pub fn in_disc(x: u32, y: u32, cx: f32, cy: f32, r: f32) -> bool {
    let (dx, dy) = (x as f32 - cx, y as f32 - cy);
    dx * dx + dy * dy <= r * r
}

/// A hard-edged disc over `bg` (None = transparent).
pub fn disc(w: u32, h: u32, (cx, cy, r): (f32, f32, f32), colour: [u8; 3], bg: Option<[u8; 3]>) -> RgbaImage {
    RgbaImage::from_fn(w, h, |x, y| match (in_disc(x, y, cx, cy, r), bg) {
        (true, _) => Rgba([colour[0], colour[1], colour[2], 255]),
        (false, Some(b)) => Rgba([b[0], b[1], b[2], 255]),
        (false, None) => Rgba([0, 0, 0, 0]),
    })
}

/// Paints an axis-aligned rectangle onto `img`.
pub fn rect(img: &mut RgbaImage, (x0, y0, x1, y1): (u32, u32, u32, u32), colour: [u8; 3]) {
    for y in y0..y1 {
        for x in x0..x1 {
            img.put_pixel(x, y, Rgba([colour[0], colour[1], colour[2], 255]));
        }
    }
}

/// Bright colours drifting in hue across and in lightness down, with strong noise: like a
/// photo, nothing flat about it.
pub fn noisy_gradient(w: u32, h: u32, seed: u32) -> RgbaImage {
    let mut s = seed.wrapping_mul(2_654_435_761).max(1);
    let mut noise = move || {
        s ^= s << 13;
        s ^= s >> 17;
        s ^= s << 5;
        (s % 81) as f32 - 40.0
    };
    RgbaImage::from_fn(w, h, |x, y| {
        let (u, v) = (x as f32 / w as f32, y as f32 / h as f32);
        let base = [255.0 * (1.0 - u), 120.0 + 135.0 * u * v, 80.0 + 175.0 * v];
        let c = base.map(|b| (b + noise()).clamp(0.0, 255.0) as u8);
        Rgba([c[0].max(90), c[1], c[2], 255])
    })
}

/// Lit cells of frame `k`'s result.
pub fn lit(plan: &NeonPlan, k: usize) -> usize {
    plan.frames[k].result.iter().filter(|c| c.is_some()).count()
}

/// Whether frame `k` uses the eraser anywhere.
pub fn erases(plan: &NeonPlan, k: usize) -> bool {
    plan.frames[k].steps.iter().any(|s| s.tool == NeonTool::Eraser)
}

/// (lit cells outside the disc, share of the disc that is lit) for frame `k`.
pub fn against_disc(plan: &NeonPlan, k: usize, (cx, cy, r): (f32, f32, f32)) -> (usize, f32) {
    let w = plan.width;
    let (mut outside, mut inside, mut total) = (0, 0, 0);
    for (i, c) in plan.frames[k].result.iter().enumerate() {
        let d = in_disc((i % w) as u32, (i / w) as u32, cx, cy, r);
        total += usize::from(d);
        match (d, c.is_some()) {
            (true, true) => inside += 1,
            (false, true) => outside += 1,
            _ => {}
        }
    }
    (outside, inside as f32 / total.max(1) as f32)
}
