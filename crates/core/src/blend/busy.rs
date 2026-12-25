// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! How busy an area looks: how far its pixels stand out from the step-back view (a leaf
//! against the foliage, a fleck of gravel), averaged over a wider window. The step-back
//! score (`seen`) only sees an area's overall colour, so a speckled area and a smooth
//! one of the same colour score alike; this tells them apart, which is what textured
//! brushes are for.
//!
//! The texture error is the sum over pixels of |source busyness - canvas busyness|.

use super::canvas::Canvas;
use crate::seen::{dist, Blur};
use crate::sim::Px;

/// Width (Gaussian sigma, canvas cells) of the window busyness is averaged over.
pub const SIGMA: f32 = 2.5;

pub struct Busy {
    w: usize,
    h: usize,
    blur: Blur,
    /// How far each canvas pixel stands out (in the first channel), and its average.
    detail: Vec<Px>,
    level: Vec<Px>,
    /// The source's average busyness.
    src: Vec<f32>,
    /// Pixels a change in the canvas reaches: the step-back blur's and this one's.
    pub reach: usize,
}

fn stand_out(cv: &Canvas, i: usize) -> Px {
    [dist(cv.lab[i], cv.blab[i]), 0.0, 0.0]
}

impl Busy {
    pub fn new(cv: &Canvas, seen_reach: usize) -> Self {
        let (w, h) = (cv.w, cv.h);
        let blur = Blur::new(w, h, SIGMA);
        let src_detail: Vec<Px> = (0..w * h).map(|i| [dist(cv.src[i], cv.bsrc[i]), 0.0, 0.0]).collect();
        let src = blur.apply(&src_detail).into_iter().map(|p| p[0]).collect();
        let detail: Vec<Px> = (0..w * h).map(|i| stand_out(cv, i)).collect();
        let level = blur.apply(&detail);
        let reach = blur.r + seen_reach;
        Self { w, h, blur, detail, level, src, reach }
    }

    /// How much busier the source is than the canvas at pixel `i` (negative: calmer).
    pub fn deficit(&self, i: usize) -> f32 {
        self.src[i] - self.level[i][0]
    }

    /// Texture error summed over the rectangle x0..x1, y0..y1.
    pub fn error(&self, (x0, y0, x1, y1): (usize, usize, usize, usize)) -> f32 {
        (y0..y1).flat_map(|y| (x0..x1).map(move |x| y * self.w + x)).map(|i| (self.src[i] - self.level[i][0]).abs()).sum()
    }

    /// The rectangle a change inside `x0..x1, y0..y1` can affect.
    pub fn around(&self, (x0, y0, x1, y1): (usize, usize, usize, usize)) -> (usize, usize, usize, usize) {
        let r = self.reach;
        (x0.saturating_sub(r), y0.saturating_sub(r), (x1 + r).min(self.w), (y1 + r).min(self.h))
    }

    /// Mean texture error per pixel.
    #[cfg(test)]
    pub fn mean_error(&self) -> f32 {
        self.error((0, 0, self.w, self.h)) / (self.w * self.h).max(1) as f32
    }

    /// Takes in a canvas change inside `rect` (already step-back blurred by the canvas).
    pub fn update(&mut self, cv: &Canvas, rect: (usize, usize, usize, usize)) {
        let (x0, y0, x1, y1) = self.around(rect);
        // Detail changes where the step-back view did; the average a blur radius further.
        for y in y0..y1 {
            for x in x0..x1 {
                self.detail[y * self.w + x] = stand_out(cv, y * self.w + x);
            }
        }
        self.blur.apply_rect(&self.detail, &mut self.level, (x0, y0, x1, y1));
    }
}
