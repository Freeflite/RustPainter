// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! The glaze passes: rank the candidates on the current canvas, paint the best one's
//! rows stroke by stroke on the simulated canvas (keeping only strokes that pay for
//! their time), and repeat until nothing pays. Each glaze sees everything painted before
//! it, so later glazes refine earlier ones. Glazes go in stage by stage, after the base
//! layers that settle each stage's pixels.

use super::canvas::{rgb, Canvas};
use super::cost::{Look, Price};
use super::rows::{best_runs, column_sums, min_run, row_lines, run_stroke};
use super::search::{rank, revalue, Candidate, Scratch};
use super::shape::Shape;
use super::stages::Stage;
use crate::color::{Lab, Rgb};
use crate::geom::Pt;
use crate::planner::Step;
use crate::sim::{DabModel, StrokeMask};

/// Most candidates tried per pass before giving up.
const TRIES: usize = 6;
/// Passes between full re-rankings of every candidate.
const RERANK: usize = 8;
/// A stroke may add at most this share of the error it removes elsewhere (keeps glazes
/// from smearing over neighbouring areas just because they win on balance).
const MAX_HARM: f32 = 0.25;

pub struct Glazer<'a> {
    pub cv: Canvas,
    pub palette: &'a [Rgb],
    /// Glaze colours: palette indices with their Oklab colours.
    pub colors: Vec<(usize, Lab)>,
    pub alphas: Vec<f32>,
    pub shapes: Vec<Shape>,
    pub dabs: DabModel,
    pub price: Price,
}

impl Glazer<'_> {
    /// The base steps with glazes after the layers that end each stage (over the pixels
    /// settled by then), from at most `max_passes` glaze passes in all.
    pub fn interleave(&mut self, base: &[Step], stages: &[Stage], max_passes: usize) -> Vec<Step> {
        let mut out = Vec::with_capacity(base.len());
        let (mut from, mut passes) = (0, 0);
        for st in stages {
            out.extend_from_slice(&base[from..st.at]);
            from = st.at;
            self.cv.make_live(&st.settled);
            let (prev, next) = (out.last().map(Look::from), base.get(st.at).map(Look::from));
            let (new, used) = self.run(prev, next, max_passes - passes);
            passes += used;
            out.extend(new);
        }
        out.extend_from_slice(&base[from..]);
        out
    }

    /// Glaze steps to go between steps that look like `prev` and `next`, from at most
    /// `max_passes` passes. Also returns the passes used.
    ///
    /// Lazy greedy: candidates keep their last value; only the leader is valued again on
    /// the current canvas, and it goes ahead if it still beats the runner-up's old value.
    /// Every `RERANK` passes (and before giving up) all are valued afresh.
    pub fn run(&mut self, mut prev: Option<Look>, next: Option<Look>, max_passes: usize) -> (Vec<Step>, usize) {
        let mut steps: Vec<Step> = Vec::new();
        let mut failed: Vec<(usize, usize, u32)> = Vec::new();
        let key = |c: &Candidate| (c.color, c.shape, (c.opacity * 100.0).round() as u32);
        let mut sc = Scratch::default();
        let (mut passes, mut fresh) = (0, 0);
        let mut cands: Vec<Candidate> = Vec::new();
        while passes < max_passes {
            if fresh == 0 {
                cands = rank(&self.cv, &self.colors, &self.alphas, &self.shapes, &self.price, prev, next);
            }
            let Some(step) = self.pick(&mut cands, &mut failed, &key, prev, next, &mut sc) else {
                if fresh == 0 {
                    break;
                }
                fresh = 0;
                continue;
            };
            fresh = (fresh + 1) % RERANK;
            prev = Some(Look::from(&step));
            // The same settings again (more rows now pay): one step for the painter.
            match steps.last_mut() {
                Some(last) if Look::from(&*last) == Look::from(&step) => last.strokes.extend(step.strokes),
                _ => steps.push(step),
            }
            passes += 1;
        }
        (steps, passes)
    }

    /// Paints the best candidate that still pays (valued again as it comes up), trying
    /// at most `TRIES` that fail. `cands` is kept sorted best first.
    fn pick(
        &mut self,
        cands: &mut Vec<Candidate>,
        failed: &mut Vec<(usize, usize, u32)>,
        key: &impl Fn(&Candidate) -> (usize, usize, u32),
        prev: Option<Look>,
        next: Option<Look>,
        sc: &mut Scratch,
    ) -> Option<Step> {
        let mut tries = 0;
        while !cands.is_empty() && tries < TRIES {
            let c = cands.remove(0);
            if failed.contains(&key(&c)) {
                continue;
            }
            let now = revalue(&self.cv, &c, &self.shapes, &self.price, prev, next, sc);
            if now.value <= 0.0 {
                continue;
            }
            if cands.first().is_some_and(|n| n.value > now.value) {
                let at = cands.partition_point(|x| x.value > now.value);
                cands.insert(at, now);
                continue;
            }
            match self.paint(&now, prev, next) {
                Some(step) => {
                    // Still worth something: back in line with its old value.
                    let at = cands.partition_point(|x| x.value > now.value);
                    cands.insert(at, now);
                    return Some(step);
                }
                None => {
                    failed.push(key(&now));
                    tries += 1;
                }
            }
        }
        None
    }

    /// The rows candidate `c` would paint: the best runs of its exact gain map.
    fn rows(&self, c: &Candidate) -> Vec<Vec<Pt>> {
        let (w, h, shape) = (self.cv.w, self.cv.h, &self.shapes[c.shape]);
        let gain = self.cv.gain_map(rgb(self.palette[c.color]), c.alpha);
        let mut cs = Vec::new();
        column_sums(&gain, w, h, &mut cs);
        let price = self.price.per_second * self.price.row();
        let (mut strokes, mut runs, mut band) = (Vec::new(), Vec::new(), Vec::new());
        let mut flip = false;
        for (y, y0, y1) in row_lines(shape, h) {
            band.clear();
            band.extend((0..w).map(|x| cs[y1 * w + x] - cs[y0 * w + x]));
            runs.clear();
            best_runs(&band, min_run(shape), price, Some(&mut runs));
            if flip {
                runs.reverse();
            }
            strokes.extend(runs.iter().map(|&(l, r)| run_stroke(shape, y, l, r, flip)));
            flip ^= !runs.is_empty();
        }
        strokes
    }

    /// Paints candidate `c` on the canvas, stroke by stroke, keeping the strokes that
    /// earn more than their time costs and do little harm. The step if it pays for itself, else None (and
    /// the canvas is left as it was).
    fn paint(&mut self, c: &Candidate, prev: Option<Look>, next: Option<Look>) -> Option<Step> {
        let shape = &self.shapes[c.shape];
        let mut step = Step { color: c.color, radius: shape.radius, opacity: c.opacity, brush: shape.kind, strokes: Vec::new() };
        let col = rgb(self.palette[c.color]);
        let mut mask = StrokeMask::new(self.cv.w, self.cv.h);
        let (mut undo, mut earned, mut secs) = (Vec::new(), 0.0, 0.0);
        let per_s = self.price.per_second;
        for s in self.rows(c) {
            mask.paint(&step, &s, &self.dabs);
            let ((helps, hurts), t) = (self.cv.stroke_gain(&mask, col), self.price.stroke(&s));
            if helps - hurts > per_s * t && hurts <= MAX_HARM * helps {
                self.cv.apply(&mask, col, &mut undo);
                (earned, secs) = (earned + helps - hurts, secs + t);
                step.strokes.push(s);
            }
            mask.clear();
        }
        let net = earned - per_s * (secs + self.price.insert(prev, Look::from(&step), next));
        if step.strokes.is_empty() || net <= 0.0 {
            self.cv.undo(&undo);
            return None;
        }
        Some(step)
    }
}
