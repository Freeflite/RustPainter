// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! A drawing of each sheet for the dry run: where every cell and mark goes, roughly as
//! it should come out. Soft and hard brushes use the current guesses; textured brushes
//! (which nobody has measured yet, that's the point) are drawn as speckled discs.

use super::spec::{Brush, Sheet, Test};
use image::{Rgb, RgbImage};

const GRID: Rgb<u8> = Rgb([40, 40, 40]);

pub fn draw(sheet: &Sheet, w: i32, h: i32) -> RgbImage {
    let mut img = RgbImage::from_pixel(w as u32, h as u32, Rgb(sheet.ground));
    for t in &sheet.tests {
        if let Some(c) = t.under {
            let [x, y, cw, ch] = t.cell;
            for py in y + 1..y + ch - 1 {
                for px in x + 1..x + cw - 1 {
                    img.put_pixel(px as u32, py as u32, Rgb(c));
                }
            }
        }
    }
    for t in &sheet.tests {
        crate::imgdraw::rect(&mut img, t.cell[0], t.cell[1], t.cell[2], t.cell[3], 1, GRID);
        for s in &t.strokes {
            mark(&mut img, t, s);
        }
    }
    img
}

/// Composites one drag: its alpha is the most any of its dabs gives a pixel.
fn mark(img: &mut RgbImage, t: &Test, pts: &[[i32; 2]]) {
    let r = t.radius_px.max(0.5);
    let step = (t.set.spacing * r).max(0.5);
    let mut dabs: Vec<(f32, f32)> = vec![(pts[0][0] as f32, pts[0][1] as f32)];
    for w in pts.windows(2) {
        let (a, b) = ((w[0][0] as f32, w[0][1] as f32), (w[1][0] as f32, w[1][1] as f32));
        let len = ((b.0 - a.0).powi(2) + (b.1 - a.1).powi(2)).sqrt();
        let n = (len / step).ceil().max(1.0) as usize;
        dabs.extend((1..=n).map(|k| (a.0 + (b.0 - a.0) * k as f32 / n as f32, a.1 + (b.1 - a.1) * k as f32 / n as f32)));
    }
    let [x, y, cw, ch] = t.cell;
    for py in y.max(0)..(y + ch).min(img.height() as i32) {
        for px in x.max(0)..(x + cw).min(img.width() as i32) {
            let a = dabs.iter().map(|&(cx, cy)| alpha(t.set.brush, px as f32 - cx, py as f32 - cy, r, px, py)).fold(0.0, f32::max) * t.set.opacity;
            if a > 0.0 {
                let p = img.get_pixel_mut(px as u32, py as u32);
                for k in 0..3 {
                    p.0[k] = (p.0[k] as f32 + (t.set.color[k] as f32 - p.0[k] as f32) * a).round() as u8;
                }
            }
        }
    }
}

fn alpha(b: Brush, dx: f32, dy: f32, r: f32, px: i32, py: i32) -> f32 {
    let d2 = (dx * dx + dy * dy) / (r * r);
    match b {
        Brush::Square => f32::from(u8::from(dx.abs().max(dy.abs()) <= r)),
        Brush::Hard => f32::from(u8::from(d2 <= 1.0)),
        Brush::Soft => (1.0 - d2).max(0.0).powi(2),
        Brush::Medium => (1.0 - d2).max(0.0).sqrt(),
        Brush::Rough | Brush::SplatterA | Brush::SplatterB => {
            let speck = (px.wrapping_mul(7919) ^ py.wrapping_mul(104_729)).rem_euclid(5) == 0;
            f32::from(u8::from(d2 <= 1.0 && speck))
        }
    }
}
