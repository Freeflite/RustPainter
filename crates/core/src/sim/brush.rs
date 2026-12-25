// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! The brush model: how a stroke's dabs are placed and how much alpha each paints.
//!
//! What one dab of each brush leaves is built in (`crate::brushes`, measured in the
//! game). The game stamps a dab every `spacing * R` along a drag; the dabs of one stroke
//! either build up (composited one after another) or a pixel keeps its strongest dab,
//! which is what the game does.

use super::flecks;
use crate::geom::{dist2, stroke_tip, Pt, Tip};
use crate::planner::{BrushKind, Step};
use crate::profile::BrushCfg;

/// How brush dabs are stamped and blended (the profile's `[brush]` settings).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DabModel {
    /// Distance between dabs as a fraction of the brush radius.
    pub spacing: f32,
    /// Overlapping dabs of one stroke composite in turn (else a pixel keeps its strongest dab).
    pub builds_up: bool,
}

impl Default for DabModel {
    fn default() -> Self {
        Self { spacing: 0.25, builds_up: true }
    }
}

impl From<&BrushCfg> for DabModel {
    fn from(b: &BrushCfg) -> Self {
        Self { spacing: b.spacing, builds_up: b.opacity_builds_up }
    }
}

/// Mean alpha of one dab at squared distance `d2` from its centre (chessboard distance
/// for the square brush, straight-line distance otherwise; flecks averaged out).
pub fn dab_alpha(kind: BrushKind, r: f32, opacity: f32, d2: f32) -> f32 {
    kind.model().alpha(opacity, d2, r * r)
}

/// Squared distance between a pixel and a dab centre, measured the way `tip` covers pixels.
fn tip_dist2(p: Pt, c: Pt, tip: Tip) -> f32 {
    match tip {
        Tip::Round => dist2(p, c),
        Tip::Square => {
            let d = (p[0] - c[0]).abs().max((p[1] - c[1]).abs());
            d * d
        }
    }
}

/// Dab centres along a polyline, one every `step` pixels starting at the first point.
pub fn dab_centres(pts: &[Pt], step: f32) -> Vec<Pt> {
    let Some(&first) = pts.first() else { return Vec::new() };
    let mut out = vec![first];
    let mut carry = 0.0;
    for s in pts.windows(2) {
        let len = dist2(s[0], s[1]).sqrt();
        if len <= 0.0 {
            continue;
        }
        let mut t = step - carry;
        while t <= len {
            let f = t / len;
            out.push([s[0][0] + (s[1][0] - s[0][0]) * f, s[0][1] + (s[1][1] - s[0][1]) * f]);
            t += step;
        }
        carry = len - (t - step);
    }
    out
}

/// The alpha one stroke paints on each pixel (zero except at `touched`).
pub struct StrokeMask {
    w: usize,
    h: usize,
    pub alpha: Vec<f32>,
    pub touched: Vec<usize>,
}

impl StrokeMask {
    pub fn new(w: usize, h: usize) -> Self {
        Self { w, h, alpha: vec![0.0; w * h], touched: Vec::new() }
    }

    fn add(&mut self, i: usize, a: f32, builds_up: bool) {
        if a <= 0.0 {
            return;
        }
        let cur = &mut self.alpha[i];
        if *cur == 0.0 {
            self.touched.push(i);
        }
        *cur = if builds_up { *cur + a - *cur * a } else { cur.max(a) };
    }

    /// Adds the stroke `pts` painted with `step`'s brush, radius and opacity.
    pub fn paint(&mut self, step: &Step, pts: &[Pt], dabs: &DabModel) {
        let (w, h, r) = (self.w, self.h, step.radius);
        let op = step.opacity.clamp(0.0, 1.0);
        let tip = step.brush.tip();
        let m = step.brush.model();
        if m.flat() && (m.strength(op) >= 1.0 || !dabs.builds_up) {
            // Exact union of capsules (identical to stamping dabs at zero spacing).
            let a = m.strength(op);
            stroke_tip(w, h, pts, r, tip, |i| self.add(i, a, false));
            return;
        }
        let (r2, seed) = (r * r, flecks::stroke_seed(step, pts));
        for (k, c) in dab_centres(pts, (dabs.spacing * r).max(0.5)).into_iter().enumerate() {
            let x0 = ((c[0] - r).floor() as i64).max(0);
            let x1 = ((c[0] + r).ceil() as i64).min(w as i64 - 1);
            let y0 = ((c[1] - r).floor() as i64).max(0);
            let y1 = ((c[1] + r).ceil() as i64).min(h as i64 - 1);
            for y in y0..=y1 {
                for x in x0..=x1 {
                    let d2 = tip_dist2([x as f32, y as f32], c, tip);
                    let a = match m.texture {
                        None => m.alpha(op, d2, r2),
                        Some(t) if flecks::lands(t.random, seed, k, c, x, y, m.hit_chance(d2, r2)) => m.hit_alpha(op, d2, r2),
                        Some(_) => 0.0,
                    };
                    self.add(y as usize * w + x as usize, a, dabs.builds_up);
                }
            }
        }
    }

    pub fn clear(&mut self) {
        for &i in &self.touched {
            self.alpha[i] = 0.0;
        }
        self.touched.clear();
    }
}
