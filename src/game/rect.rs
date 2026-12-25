// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! Screen rectangles in physical pixels.

use image::RgbImage;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScreenRect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl ScreenRect {
    /// Point at fractions (fx, fy) of the rectangle: (0, 0) is its top-left pixel and
    /// (1, 1) its bottom-right pixel.
    pub fn at(&self, fx: f32, fy: f32) -> (i32, i32) {
        (self.x + (fx * (self.w - 1) as f32).round() as i32, self.y + (fy * (self.h - 1) as f32).round() as i32)
    }

    /// Sub-rectangle between two fractional corners.
    pub fn sub(&self, fx0: f32, fy0: f32, fx1: f32, fy1: f32) -> ScreenRect {
        let (x0, y0) = self.at(fx0, fy0);
        let (x1, y1) = self.at(fx1, fy1);
        ScreenRect { x: x0, y: y0, w: (x1 - x0 + 1).max(1), h: (y1 - y0 + 1).max(1) }
    }

    /// This rectangle cut out of a full-screen screenshot (clamped to the image).
    pub fn crop(&self, shot: &RgbImage) -> RgbImage {
        let x = self.x.clamp(0, shot.width() as i32 - 1) as u32;
        let y = self.y.clamp(0, shot.height() as i32 - 1) as u32;
        let w = (self.w as u32).min(shot.width() - x).max(1);
        let h = (self.h as u32).min(shot.height() - y).max(1);
        image::imageops::crop_imm(shot, x, y, w, h).to_image()
    }
}

impl From<rustpainter_picker::Rect> for ScreenRect {
    fn from(r: rustpainter_picker::Rect) -> Self {
        ScreenRect { x: r.x, y: r.y, w: r.w, h: r.h }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fractions_hit_corners() {
        let r = ScreenRect { x: 10, y: 20, w: 101, h: 51 };
        assert_eq!(r.at(0.0, 0.0), (10, 20));
        assert_eq!(r.at(1.0, 1.0), (110, 70));
        assert_eq!(r.at(0.5, 0.5), (60, 45));
        assert_eq!(r.sub(0.0, 0.0, 0.5, 1.0), ScreenRect { x: 10, y: 20, w: 51, h: 51 });
    }
}
