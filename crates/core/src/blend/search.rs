// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! Ranks every glaze candidate (colour x strength x brush) by what it would earn on the
//! current canvas: rows of strokes over the runs that gain the most, minus the time
//! they and the UI changes take, all priced in error. Gains are estimated by mixing in
//! Oklab (the exact sRGB mix is checked when a candidate is painted).

use super::canvas::Canvas;
use super::cost::{Look, Price};
use super::rows::{best_runs, column_sums, min_run, row_lines};
use super::shape::Shape;
use crate::color::Lab;
use crate::seen::SHARP;

/// A glaze step to try.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Candidate {
    pub color: usize,
    pub shape: usize,
    /// Typed opacity and the mean alpha it gives.
    pub opacity: f32,
    pub alpha: f32,
    /// Estimated error reduction minus the price of its time.
    pub value: f32,
    /// The glaze strength its gain map was made with, and its colour in Oklab.
    pub alpha_mix: f32,
    pub lab: Lab,
}

impl Candidate {
    pub fn look(&self, shapes: &[Shape]) -> Look {
        let s = &shapes[self.shape];
        Look { color: self.color, radius: s.radius, kind: s.kind, opacity: self.opacity }
    }
}

/// Estimated step-back error reduction per pixel of compositing colour `c` (Oklab) at
/// alpha `a`, blurred view plus a share of the sharp one (as `Canvas::gain`).
fn approx_gain(cv: &Canvas, c: Lab, a: f32, out: &mut Vec<f32>) {
    let mix = |p: &Lab, s: &Lab, e: f32| {
        let d = [0, 1, 2].map(|k| p[k] + a * (c[k] - p[k]) - s[k]);
        e - (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt()
    };
    out.clear();
    out.extend((0..cv.w * cv.h).map(|i| {
        if !cv.live[i] {
            return 0.0;
        }
        mix(&cv.blab[i], &cv.bsrc[i], cv.berr[i]) + SHARP * mix(&cv.lab[i], &cv.src[i], cv.err[i])
    }));
}

/// The value of painting `shape` rows over the best runs of a gain map given as column
/// sums `cs`.
pub fn rows_value(cs: &[f32], w: usize, h: usize, shape: &Shape, price: f32, band: &mut Vec<f32>) -> f32 {
    let mut v = 0.0;
    for (_, y0, y1) in row_lines(shape, h) {
        band.clear();
        band.extend((0..w).map(|x| cs[y1 * w + x] - cs[y0 * w + x]));
        v += best_runs(band, min_run(shape), price, None);
    }
    v
}

/// Scratch buffers for valuing candidates.
#[derive(Default)]
pub struct Scratch {
    gain: Vec<f32>,
    cs: Vec<f32>,
    band: Vec<f32>,
}

/// `c` valued again on the current canvas (between `prev` and `next`).
pub fn revalue(cv: &Canvas, c: &Candidate, shapes: &[Shape], price: &Price, prev: Option<Look>, next: Option<Look>, sc: &mut Scratch) -> Candidate {
    approx_gain(cv, c.lab, c.alpha_mix, &mut sc.gain);
    column_sums(&sc.gain, cv.w, cv.h, &mut sc.cs);
    let earn = rows_value(&sc.cs, cv.w, cv.h, &shapes[c.shape], price.per_second * price.row(), &mut sc.band);
    Candidate { value: earn - price.per_second * price.insert(prev, c.look(shapes), next), ..*c }
}

/// All candidates worth more than nothing, best first. `colors` are palette indices
/// with their Oklab colours; `alphas` the glaze strengths to try.
/// `prev` and `next` are the steps the glaze goes between. Colours are valued in
/// parallel.
pub fn rank(cv: &Canvas, colors: &[(usize, Lab)], alphas: &[f32], shapes: &[Shape], price: &Price, prev: Option<Look>, next: Option<Look>) -> Vec<Candidate> {
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get()).min(colors.len()).max(1);
    let chunk = colors.len().div_ceil(threads);
    let mut out: Vec<Candidate> = std::thread::scope(|s| {
        let jobs: Vec<_> = colors.chunks(chunk).map(|part| s.spawn(move || rank_colors(cv, part, alphas, shapes, price, prev, next))).collect();
        jobs.into_iter().flat_map(|j| j.join().unwrap_or_default()).collect()
    });
    out.sort_by(|a, b| b.value.total_cmp(&a.value));
    out
}

fn rank_colors(cv: &Canvas, colors: &[(usize, Lab)], alphas: &[f32], shapes: &[Shape], price: &Price, prev: Option<Look>, next: Option<Look>) -> Vec<Candidate> {
    let (w, h) = (cv.w, cv.h);
    let row_price = price.per_second * price.row();
    let mut sc = Scratch::default();
    let mut out = Vec::new();
    for &(color, lab) in colors {
        for &a in alphas {
            approx_gain(cv, lab, a, &mut sc.gain);
            column_sums(&sc.gain, w, h, &mut sc.cs);
            for (si, shape) in shapes.iter().enumerate() {
                let Some(opacity) = shape.opacity_for(a) else { continue };
                let mut c = Candidate { color, shape: si, opacity, alpha: shape.alpha_at(opacity), value: 0.0, alpha_mix: a, lab };
                let earn = rows_value(&sc.cs, w, h, shape, row_price, &mut sc.band);
                c.value = earn - price.per_second * price.insert(prev, c.look(shapes), next);
                if c.value > 0.0 {
                    out.push(c);
                }
            }
        }
    }
    out
}
