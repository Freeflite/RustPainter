// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! The walker: follows edges, curves and thin lines with continuous strokes.

use super::layer::Layer;
use crate::geom::{self, dist2, Pt};
use std::f32::consts::PI;

const MAX_POINTS: usize = 4000;

impl Layer<'_> {
    /// Follows edges, curves and thin lines with continuous strokes.
    pub(super) fn walk_all(&mut self, r: f32, valid: &[bool], reach: &[bool], min_gain: usize, strokes: &mut Vec<Vec<Pt>>) {
        let (w, h) = (self.w, self.h);
        let step = r.clamp(2.0, 10.0);
        let mut deferred = vec![false; w * h];
        let mut log = Vec::new();
        for seed in 0..w * h {
            if self.left == 0 {
                break;
            }
            if !self.remaining[seed] || !reach[seed] || deferred[seed] {
                continue;
            }
            let Some(start) = self.best_start(seed % w, seed / w, r, valid) else {
                deferred[seed] = true;
                continue;
            };
            log.clear();
            self.mark(start, start, r, &mut log);
            let fwd = self.walk(start, r, step, None, &mut log);
            let back = match fwd.first() {
                Some(f) => {
                    let heading = (start[1] - f[1]).atan2(start[0] - f[0]);
                    self.walk(start, r, step, Some(heading), &mut log)
                }
                None => Vec::new(),
            };
            if log.len() < min_gain {
                // Not worth a stroke with this brush; leave it for a smaller one.
                self.unmark(&log);
                for &i in &log {
                    deferred[i] = true;
                }
                deferred[seed] = true;
                continue;
            }
            let mut pts: Vec<Pt> = back.into_iter().rev().collect();
            pts.push(start);
            pts.extend(fwd);
            // Straighten the path where that stays within tolerance (fewer corners =
            // fewer frames), as long as it still keeps off finished work.
            let simple = geom::simplify(&pts, self.cfg.simplify_tolerance);
            if simple.len() < pts.len() && self.path_allowed(&simple, r) {
                self.unmark(&log);
                log.clear();
                self.mark_path(&simple, r, &mut log);
                pts = simple;
            }
            strokes.push(pts);
        }
    }

    /// The valid brush center near `(sx, sy)` that paints the most new pixels.
    fn best_start(&self, sx: usize, sy: usize, r: f32, valid: &[bool]) -> Option<Pt> {
        let (w, h) = (self.w as i64, self.h as i64);
        let ri = r.floor() as i64;
        let grid = ((r / 3.0).floor() as i64).max(1);
        let mut best: Option<(usize, Pt)> = None;
        // Coarse search first; a full search only if the coarse grid found nothing.
        for g in [grid, 1] {
            let mut dy = -ri;
            while dy <= ri {
                let mut dx = -ri;
                while dx <= ri {
                    let (x, y) = (sx as i64 + dx, sy as i64 + dy);
                    if self.within(dx, dy, r)
                        && x >= 0
                        && y >= 0
                        && x < w
                        && y < h
                        && valid[(y * w + x) as usize]
                    {
                        let c = [x as f32, y as f32];
                        if let Some(gain) = self.eval(c, c, r) {
                            if gain > 0 && best.is_none_or(|(b, _)| gain > b) {
                                best = Some((gain, c));
                            }
                        }
                    }
                    dx += g;
                }
                dy += g;
            }
            if best.is_some() || g == 1 {
                break;
            }
        }
        best.map(|(_, c)| c)
    }

    /// Greedy walk from `start`, preferring to keep going straight, while each step
    /// paints enough new pixels. Returns the points after `start`.
    fn walk(&mut self, start: Pt, r: f32, step: f32, heading: Option<f32>, log: &mut Vec<usize>) -> Vec<Pt> {
        const TURNS: [f32; 13] = [0.0, 15.0, -15.0, 30.0, -30.0, 45.0, -45.0, 60.0, -60.0, 90.0, -90.0, 120.0, -120.0];
        let (wf, hf) = (self.w as f32, self.h as f32);
        let mut pts = Vec::new();
        let mut p = start;
        let mut heading = heading;
        for _ in 0..MAX_POINTS {
            let cands: Vec<(f32, f32)> = match heading {
                Some(hd) => TURNS.iter().map(|t| (hd + t.to_radians(), t.abs().to_radians())).collect(),
                None => (0..16).map(|k| (k as f32 * PI / 8.0, 0.0)).collect(),
            };
            let mut best: Option<(f32, Pt)> = None;
            for (ang, turn) in cands {
                for len in [step, (step * 0.5).max(1.0)] {
                    let q = [(p[0] + len * ang.cos()).round(), (p[1] + len * ang.sin()).round()];
                    if q == p || q[0] < 0.0 || q[1] < 0.0 || q[0] >= wf || q[1] >= hf {
                        continue;
                    }
                    // Blocked at full length: try the shorter step.
                    let Some(gain) = self.eval(p, q, r) else { continue };
                    let rate = gain as f32 / dist2(p, q).sqrt();
                    if gain > 0 && rate >= self.cfg.min_gain_per_px {
                        let score = rate * (1.0 - 0.3 * turn / PI);
                        if best.is_none_or(|(s, _)| score > s) {
                            best = Some((score, q));
                        }
                    }
                    break;
                }
            }
            let Some((_, q)) = best else { break };
            self.mark(p, q, r, log);
            heading = Some((q[1] - p[1]).atan2(q[0] - p[0]));
            pts.push(q);
            p = q;
        }
        pts
    }
}
