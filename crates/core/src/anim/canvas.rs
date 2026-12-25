// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! A small floating-point canvas with premultiplied alpha, so resizing, turning and
//! blending pictures never leaves dark fringes around their edges.

use super::resize;
use image::{Rgba, RgbaImage};

/// Alpha above which a pixel counts as lit (visible at all).
pub(crate) const LIT: f32 = 0.03;

/// Premultiplied RGBA pixels, each channel 0..1.
#[derive(Debug, Clone)]
pub(crate) struct Canvas {
    pub w: u32,
    pub h: u32,
    pub px: Vec<[f32; 4]>,
}

impl Canvas {
    /// A fully transparent canvas.
    pub fn blank(w: u32, h: u32) -> Canvas {
        Canvas { w, h, px: vec![[0.0; 4]; (w as usize) * (h as usize)] }
    }

    /// The scale that fits an `iw` x `ih` picture inside `w` x `h` with its aspect kept.
    pub fn fit_scale(iw: u32, ih: u32, w: u32, h: u32) -> f32 {
        if iw == 0 || ih == 0 {
            return 1.0;
        }
        (w as f32 / iw as f32).min(h as f32 / ih as f32)
    }

    /// `img` resized by `scale` and centred on a `w` x `h` transparent canvas
    /// (anything that doesn't fit is cut off).
    pub fn place(img: &RgbaImage, scale: f32, w: u32, h: u32) -> Canvas {
        let mut out = Canvas::blank(w, h);
        let (iw, ih) = img.dimensions();
        if iw == 0 || ih == 0 || w == 0 || h == 0 {
            return out;
        }
        let tw = ((iw as f32 * scale).round() as u32).max(1);
        let th = ((ih as f32 * scale).round() as u32).max(1);
        let sized = resize::premultiplied(img, tw, th);
        let ox = (w as i64 - tw as i64) / 2;
        let oy = (h as i64 - th as i64) / 2;
        for (i, p) in sized.iter().enumerate() {
            let (cx, cy) = ((i % tw as usize) as i64 + ox, (i / tw as usize) as i64 + oy);
            if cx >= 0 && cy >= 0 && cx < w as i64 && cy < h as i64 {
                let a = p[3].clamp(0.0, 1.0);
                // Premultiplied colour can never exceed its alpha.
                let c = |v: f32| v.clamp(0.0, a);
                out.px[cy as usize * w as usize + cx as usize] = [c(p[0]), c(p[1]), c(p[2]), a];
            }
        }
        out
    }

    /// The pixel at (x, y); outside the canvas is transparent unless `wrap`, which
    /// repeats the canvas in both directions.
    pub fn get(&self, x: i64, y: i64, wrap: bool) -> [f32; 4] {
        let (w, h) = (self.w as i64, self.h as i64);
        let (x, y) = if wrap { (x.rem_euclid(w), y.rem_euclid(h)) } else { (x, y) };
        if x < 0 || y < 0 || x >= w || y >= h {
            return [0.0; 4];
        }
        self.px[(y * w + x) as usize]
    }

    /// Bilinear sample with pixel centres at whole numbers.
    pub fn sample(&self, x: f32, y: f32, wrap: bool) -> [f32; 4] {
        let (x0, y0) = (x.floor(), y.floor());
        let (fx, fy) = (x - x0, y - y0);
        let (ix, iy) = (x0 as i64, y0 as i64);
        let a = self.get(ix, iy, wrap);
        let b = self.get(ix + 1, iy, wrap);
        let c = self.get(ix, iy + 1, wrap);
        let d = self.get(ix + 1, iy + 1, wrap);
        std::array::from_fn(|i| {
            let top = a[i] + (b[i] - a[i]) * fx;
            let bottom = c[i] + (d[i] - c[i]) * fx;
            top + (bottom - top) * fy
        })
    }

    /// Whether column `x` has nothing lit in it.
    pub fn column_empty(&self, x: u32) -> bool {
        (0..self.h).all(|y| self.px[(y * self.w + x) as usize][3] < LIT)
    }

    /// Back to ordinary 8-bit RGBA; fully transparent where nothing is.
    pub fn to_rgba(&self) -> RgbaImage {
        RgbaImage::from_fn(self.w, self.h, |x, y| {
            let p = self.px[(y * self.w + x) as usize];
            let a = p[3].clamp(0.0, 1.0);
            if a * 255.0 < 0.5 {
                return Rgba([0, 0, 0, 0]);
            }
            let ch = |v: f32| ((v / a).clamp(0.0, 1.0) * 255.0).round() as u8;
            Rgba([ch(p[0]), ch(p[1]), ch(p[2]), (a * 255.0).round() as u8])
        })
    }
}
