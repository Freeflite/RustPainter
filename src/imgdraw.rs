// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! Tiny drawing helpers for annotated debug images (boxes, crosses, circles).

use image::{Rgb, RgbImage};

pub const GREEN: Rgb<u8> = Rgb([40, 230, 70]);
pub const RED: Rgb<u8> = Rgb([255, 40, 40]);
pub const CYAN: Rgb<u8> = Rgb([40, 220, 255]);
pub const MAGENTA: Rgb<u8> = Rgb([255, 40, 255]);
pub const YELLOW: Rgb<u8> = Rgb([255, 230, 40]);

fn put(img: &mut RgbImage, x: i32, y: i32, c: Rgb<u8>) {
    if x >= 0 && y >= 0 && (x as u32) < img.width() && (y as u32) < img.height() {
        img.put_pixel(x as u32, y as u32, c);
    }
}

pub fn rect(img: &mut RgbImage, x: i32, y: i32, w: i32, h: i32, thick: i32, c: Rgb<u8>) {
    for t in 0..thick {
        for i in x..x + w {
            put(img, i, y + t, c);
            put(img, i, y + h - 1 - t, c);
        }
        for j in y..y + h {
            put(img, x + t, j, c);
            put(img, x + w - 1 - t, j, c);
        }
    }
}

pub fn cross(img: &mut RgbImage, x: i32, y: i32, arm: i32, c: Rgb<u8>) {
    for d in -arm..=arm {
        for t in -1..=1 {
            put(img, x + d, y + t, c);
            put(img, x + t, y + d, c);
        }
    }
}

pub fn circle(img: &mut RgbImage, x: f32, y: f32, r: f32, c: Rgb<u8>) {
    let steps = (r * 8.0).max(16.0) as i32;
    for k in 0..steps {
        let a = k as f32 / steps as f32 * std::f32::consts::TAU;
        put(img, (x + r * a.cos()).round() as i32, (y + r * a.sin()).round() as i32, c);
    }
}
