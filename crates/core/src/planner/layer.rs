// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! Per-color planning state: what may be painted, what is left, and one pass per brush radius.

use crate::edt::dist_sq;
use crate::geom::{capsule_tip, Pt, Tip, EPS};
use crate::profile::PlannerCfg;
use std::f32::consts::PI;

pub(super) struct Layer<'a> {
    pub(super) w: usize,
    pub(super) h: usize,
    pub(super) allowed: &'a [bool],
    /// Finished pixels a link between strokes may cross (spill).
    pub(super) near: &'a [bool],
    /// Pixels of this layer's color that still need paint.
    pub(super) remaining: Vec<bool>,
    pub(super) left: usize,
    pub(super) cfg: &'a PlannerCfg,
    /// Thin-line pass: finished pixels may be painted over (each one costs a third of
    /// a newly painted pixel) instead of blocking the brush.
    pub(super) relaxed: bool,
    pub(super) tip: Tip,
}

/// In the thin-line pass, this many spilled pixels cancel out one newly painted one.
const SPILL_COST: usize = 3;

impl Layer<'_> {
    /// New pixels a brush segment would paint, or None if it would touch a pixel
    /// this layer must not paint. In the thin-line pass, spill reduces the gain instead.
    pub(super) fn eval(&self, a: Pt, b: Pt, r: f32) -> Option<usize> {
        let (mut gain, mut spill) = (0usize, 0usize);
        let (allowed, rem, relaxed) = (self.allowed, &self.remaining, self.relaxed);
        let ok = capsule_tip(self.w, self.h, a, b, r, self.tip, |i| {
            if !allowed[i] {
                spill += 1;
                return relaxed;
            }
            if rem[i] {
                gain += 1;
            }
            true
        });
        ok.then_some(gain.saturating_sub(spill / SPILL_COST))
    }

    /// Whether an offset lies inside the brush tip of radius `r`.
    pub(super) fn within(&self, dx: i64, dy: i64, r: f32) -> bool {
        match self.tip {
            Tip::Round => (dx * dx + dy * dy) as f32 <= r * r + EPS,
            Tip::Square => dx.abs().max(dy.abs()) as f32 <= r + EPS,
        }
    }

    /// Paints what the normal passes couldn't reach without spilling: lines and specks
    /// narrower than the smallest brush get painted a brush wide, as long as each stroke
    /// paints clearly more new pixels than it spills onto.
    pub(super) fn thin_pass(&mut self, r: f32) -> Vec<Vec<Pt>> {
        let everywhere = vec![true; self.w * self.h];
        let mut strokes = Vec::new();
        self.relaxed = true;
        self.walk_all(r, &everywhere, &everywhere, 1, &mut strokes);
        self.relaxed = false;
        strokes
    }

    /// Marks a brush segment as painted; logs newly painted pixels.
    pub(super) fn mark(&mut self, a: Pt, b: Pt, r: f32, log: &mut Vec<usize>) -> usize {
        let mut gain = 0;
        let rem = &mut self.remaining;
        capsule_tip(self.w, self.h, a, b, r, self.tip, |i| {
            if rem[i] {
                rem[i] = false;
                log.push(i);
                gain += 1;
            }
            true
        });
        self.left -= gain;
        gain
    }

    pub(super) fn mark_path(&mut self, pts: &[Pt], r: f32, log: &mut Vec<usize>) {
        if pts.len() == 1 {
            self.mark(pts[0], pts[0], r, log);
        }
        for s in pts.windows(2) {
            self.mark(s[0], s[1], r, log);
        }
    }

    pub(super) fn path_allowed(&self, pts: &[Pt], r: f32) -> bool {
        pts.windows(2).all(|s| self.eval(s[0], s[1], r).is_some())
    }

    /// Finished pixels a link from `a` to `b` would damage, or None if it would cross
    /// anything other than allowed or near-color pixels.
    pub(super) fn link_damage(&self, a: Pt, b: Pt, r: f32) -> Option<usize> {
        let mut damage = 0;
        let (allowed, near) = (self.allowed, self.near);
        let ok = capsule_tip(self.w, self.h, a, b, r, self.tip, |i| {
            if allowed[i] {
                return true;
            }
            if near[i] {
                damage += 1;
                return true;
            }
            false
        });
        ok.then_some(damage)
    }

    /// Whether the brush can travel from `a` to `b` without harm, continuing the drag.
    pub(super) fn links(&self, a: Pt, b: Pt, r: f32) -> bool {
        self.link_damage(a, b, r).is_some_and(|d| d <= self.cfg.link_max_damage)
    }

    /// Joins consecutive strokes into one continuous drag wherever the brush can
    /// travel between them without harm: lifting and re-placing the brush costs
    /// several frames, continuing a drag costs one.
    pub(super) fn link(&self, strokes: Vec<Vec<Pt>>, r: f32) -> Vec<Vec<Pt>> {
        let mut out: Vec<Vec<Pt>> = Vec::with_capacity(strokes.len());
        for s in strokes {
            if let Some(last) = out.last_mut() {
                let (a, b) = (*last.last().unwrap(), s[0]);
                if self.links(a, b, r) {
                    let skip = usize::from(a == b);
                    last.extend_from_slice(&s[skip..]);
                    continue;
                }
            }
            out.push(s);
        }
        out
    }

    pub(super) fn unmark(&mut self, log: &[usize]) {
        for &i in log {
            self.remaining[i] = true;
        }
        self.left += log.len();
    }

    /// All strokes for one brush radius.
    pub(super) fn pass(&mut self, r: f32, smallest: bool, dsq_out: &[f32]) -> Vec<Vec<Pt>> {
        let (w, h) = (self.w, self.h);
        let r2 = r * r;
        // Valid brush centers: the whole dab stays on allowed pixels.
        let valid: Vec<bool> = dsq_out.iter().map(|&d| d > r2).collect();
        // Pixels some valid dab can reach.
        let to_valid = dist_sq(&valid, w, h, self.tip);
        let reach: Vec<bool> = to_valid.iter().map(|&d| d <= r2 + EPS).collect();
        let goal = (0..w * h).filter(|&i| self.remaining[i] && reach[i]).count();
        let min_gain = if smallest { 1 } else { ((self.cfg.min_stroke_gain * PI * r2).ceil() as usize).max(1) };
        if goal == 0 || goal < min_gain {
            return Vec::new();
        }
        let mut strokes = Vec::new();
        if r >= self.cfg.raster_min_radius {
            self.rows(r, &valid, &reach, min_gain, &mut strokes);
        }
        self.walk_all(r, &valid, &reach, min_gain, &mut strokes);
        strokes
    }
}
