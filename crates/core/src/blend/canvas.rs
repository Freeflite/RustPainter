// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! The simulated canvas the glazes are planned on: colours exactly as `sim::render`
//! composites them, and how far each pixel looks from the source (`seen`: the blurred
//! difference plus a share of the sharp one).
//!
//! Only "live" pixels count: those no later flat stroke will cover. A glaze leaves the
//! others alone (they get painted over), so spilling onto them is free.

use crate::color::{Lab, Rgb};
use crate::seen::{self, dist, lab, Blur, SHARP};
use crate::sim::{Px, StrokeMask};
use image::RgbImage;

pub fn rgb(c: Rgb) -> Px {
    [c[0] as f32, c[1] as f32, c[2] as f32]
}

/// `p` with colour `c` composited over it at alpha `a` (the renderer's formula).
pub fn over(p: Px, c: Px, a: f32) -> Px {
    let mut q = p;
    for ch in 0..3 {
        q[ch] += (c[ch] - q[ch]) * a;
    }
    q
}

pub struct Canvas {
    pub w: usize,
    pub h: usize,
    /// Simulated colour per pixel, in Oklab (after rounding to 8 bits), the source in
    /// Oklab, and the distance between them.
    pub px: Vec<Px>,
    pub lab: Vec<Lab>,
    pub src: Vec<Lab>,
    pub err: Vec<f32>,
    /// The same three for the step-back (blurred) view.
    pub blab: Vec<Lab>,
    pub bsrc: Vec<Lab>,
    pub berr: Vec<f32>,
    bpx: Vec<Px>,
    blur: Blur,
    /// Pixels no later flat stroke covers.
    pub live: Vec<bool>,
}

impl Canvas {
    pub fn new(w: usize, h: usize, px: Vec<Px>, source: &RgbImage) -> Self {
        let blur = Blur::new(w, h, seen::SIGMA);
        let src_px: Vec<Px> = source.pixels().map(|p| rgb(p.0)).collect();
        let src: Vec<Lab> = src_px.iter().map(|&p| lab(p)).collect();
        let bsrc: Vec<Lab> = blur.apply(&src_px).into_iter().map(lab).collect();
        let lab_px: Vec<Lab> = px.iter().map(|&p| lab(p)).collect();
        let err = lab_px.iter().zip(&src).map(|(&a, &b)| dist(a, b)).collect();
        let bpx = blur.apply(&px);
        let blab: Vec<Lab> = bpx.iter().map(|&p| lab(p)).collect();
        let berr = blab.iter().zip(&bsrc).map(|(&a, &b)| dist(a, b)).collect();
        Self { w, h, px, lab: lab_px, src, err, blab, bsrc, berr, bpx, blur, live: vec![false; w * h] }
    }

    pub fn make_live(&mut self, pixels: &[usize]) {
        for &i in pixels {
            self.live[i] = true;
        }
    }

    /// Sum of the per-pixel step-back errors.
    #[allow(dead_code)]
    pub fn total_error(&self) -> f64 {
        self.berr.iter().zip(&self.err).map(|(&b, &e)| seen::pixel_error(b, e) as f64).sum()
    }

    /// Step-back error summed over the rectangle x0..x1, y0..y1.
    pub fn error_in(&self, (x0, y0, x1, y1): (usize, usize, usize, usize)) -> f32 {
        (y0..y1).flat_map(|y| (x0..x1).map(move |x| y * self.w + x)).map(|i| seen::pixel_error(self.berr[i], self.err[i])).sum()
    }

    /// Error reduction of live pixel `i` if `c` were composited at alpha `a` (0 elsewhere).
    /// The blurred view counts as if the glaze covered the pixel's neighbours alike,
    /// which holds inside a glaze (its alpha changes slowly).
    pub fn gain(&self, i: usize, c: Px, a: f32) -> f32 {
        if !self.live[i] {
            return 0.0;
        }
        let blurred = self.berr[i] - dist(lab(over(self.bpx[i], c, a)), self.bsrc[i]);
        let sharp = self.err[i] - dist(lab(over(self.px[i], c, a)), self.src[i]);
        blurred + SHARP * sharp
    }

    /// Error reduction per pixel if `c` were composited everywhere at alpha `a`
    /// (computed in parallel bands of rows).
    pub fn gain_map(&self, c: Px, a: f32) -> Vec<f32> {
        let n = self.w * self.h;
        let mut out = vec![0.0; n];
        let threads = std::thread::available_parallelism().map_or(4, |t| t.get()).max(1);
        let band = self.h.div_ceil(threads).max(1) * self.w;
        std::thread::scope(|s| {
            for (k, part) in out.chunks_mut(band).enumerate() {
                s.spawn(move || {
                    for (j, g) in part.iter_mut().enumerate() {
                        *g = self.gain(k * band + j, c, a);
                    }
                });
            }
        });
        out
    }

    /// What the stroke in `mask` would do in colour `c`: the error it removes where it
    /// helps and the error it adds where it hurts.
    pub fn stroke_gain(&self, mask: &StrokeMask, c: Px) -> (f32, f32) {
        mask.touched.iter().map(|&i| self.gain(i, c, mask.alpha[i])).fold((0.0, 0.0), |(g, l), v| if v > 0.0 { (g + v, l) } else { (g, l - v) })
    }

    /// Composites the stroke in `mask` in colour `c` onto the live pixels, logging each
    /// pixel's old state.
    pub fn apply(&mut self, mask: &StrokeMask, c: Px, undo: &mut Vec<(usize, Px)>) {
        let from = undo.len();
        for &i in &mask.touched {
            if self.live[i] {
                undo.push((i, self.px[i]));
                self.set(i, over(self.px[i], c, mask.alpha[i]));
            }
        }
        self.reblur(&undo[from..]);
    }

    /// Restores the pixels logged by `apply`, newest first.
    pub fn undo(&mut self, undo: &[(usize, Px)]) {
        for &(i, p) in undo.iter().rev() {
            self.set(i, p);
        }
        self.reblur(undo);
    }

    fn set(&mut self, i: usize, p: Px) {
        self.px[i] = p;
        self.lab[i] = lab(p);
        self.err[i] = dist(self.lab[i], self.src[i]);
    }

    /// Updates the blurred view around the pixels in `changed`.
    fn reblur(&mut self, changed: &[(usize, Px)]) {
        if changed.is_empty() {
            return;
        }
        let (mut x0, mut y0, mut x1, mut y1) = (usize::MAX, usize::MAX, 0, 0);
        for &(i, _) in changed {
            let (x, y) = (i % self.w, i / self.w);
            (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x), y1.max(y));
        }
        let r = self.blur.r;
        let rect = (x0.saturating_sub(r), y0.saturating_sub(r), (x1 + r + 1).min(self.w), (y1 + r + 1).min(self.h));
        self.blur.apply_rect(&self.px, &mut self.bpx, rect);
        for y in rect.1..rect.3 {
            for i in y * self.w + rect.0..y * self.w + rect.2 {
                self.blab[i] = lab(self.bpx[i]);
                self.berr[i] = dist(self.blab[i], self.bsrc[i]);
            }
        }
    }
}
