// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! How much to shrink a picture so that no frame of its animation pushes lit pixels off
//! the sign (a spinning square's corners, a bounce near the top). Scrolls wrap instead.

use super::canvas::{Canvas, LIT};
use super::keys::Key;

/// The scale (at most 1) that keeps every lit pixel of `c` on the canvas in every
/// visible, non-wrapping frame of `keys`.
pub(crate) fn shrink_to_fit(c: &Canvas, keys: &[Key]) -> f32 {
    let moving: Vec<&Key> = keys
        .iter()
        .filter(|k| k.visible && !k.wrap && (k.angle_deg != 0.0 || k.dx != 0.0 || k.dy != 0.0 || k.sx.abs() > 1.0 || k.sy.abs() > 1.0))
        .collect();
    if moving.is_empty() {
        return 1.0;
    }
    // Pixel centres may reach half a pixel in from each edge.
    let hw = c.w as f32 / 2.0 - 0.5;
    let hh = c.h as f32 / 2.0 - 0.5;
    let turns: Vec<(f32, f32, &Key)> = moving
        .iter()
        .map(|k| {
            let (s, co) = k.angle_deg.to_radians().sin_cos();
            (s, co, *k)
        })
        .collect();
    let mut f = 1.0f32;
    for y in 0..c.h {
        for x in 0..c.w {
            if c.px[(y * c.w + x) as usize][3] < LIT {
                continue;
            }
            let px = x as f32 + 0.5 - c.w as f32 / 2.0;
            let py = y as f32 + 0.5 - c.h as f32 / 2.0;
            for &(s, co, k) in &turns {
                let (ax, ay) = (px * k.sx, py * k.sy);
                let rx = (ax * co - ay * s).abs();
                let ry = (ax * s + ay * co).abs();
                let room_x = (hw - (k.dx * c.w as f32).abs()).max(0.0);
                let room_y = (hh - (k.dy * c.h as f32).abs()).max(0.0);
                if rx > room_x {
                    f = f.min(room_x / rx);
                }
                if ry > room_y {
                    f = f.min(room_y / ry);
                }
            }
        }
    }
    f.clamp(0.05, 1.0)
}
