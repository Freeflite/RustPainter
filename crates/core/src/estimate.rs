// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! Paint-time estimates for a plan, and for the dot-matrix approach as a baseline.
//!
//! The game fills a drag with brush dabs (the SPACING setting), so time is counted in
//! waits per stroke corner, not per pixel painted.

use crate::geom::{dist2, Pt};
use crate::planner::{BrushKind, Plan};
use crate::profile::TimingCfg;
use serde::Serialize;

#[derive(Debug, Clone, Default, Serialize)]
pub struct Estimate {
    pub seconds: f64,
    pub stroke_s: f64,
    pub switch_s: f64,
    pub strokes: usize,
    pub vertices: usize,
    pub brush_px: f64,
    pub color_switches: usize,
    /// Brush SIZE changes.
    pub brush_switches: usize,
    /// Brush type changes (hard/soft) between steps.
    pub kind_switches: usize,
    /// OPACITY changes between steps.
    pub opacity_switches: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct LayerEstimate {
    pub color: usize,
    pub strokes: usize,
    pub radii: Vec<f32>,
    pub seconds: f64,
}

struct Clock<'a> {
    t: &'a TimingCfg,
    e: Estimate,
    color: Option<usize>,
    radius: Option<f32>,
    /// Brush type and opacity of the previous step (the first step's are set up front).
    look: Option<(BrushKind, f32)>,
}

impl<'a> Clock<'a> {
    fn new(t: &'a TimingCfg) -> Self {
        Self { t, e: Estimate::default(), color: None, radius: None, look: None }
    }

    /// Brush type and opacity changes from the previous step.
    fn look(&mut self, kind: BrushKind, opacity: f32) -> f64 {
        let Some((k, o)) = self.look.replace((kind, opacity)) else { return 0.0 };
        let (dk, dop) = (usize::from(k != kind), usize::from(o != opacity));
        self.e.kind_switches += dk;
        self.e.opacity_switches += dop;
        let s = dk as f64 * self.t.kind_switch as f64 + dop as f64 * self.t.opacity_switch as f64;
        self.e.switch_s += s;
        s
    }

    fn select(&mut self, color: usize, radius: f32) -> f64 {
        let mut s = 0.0;
        if self.color != Some(color) {
            self.color = Some(color);
            self.e.color_switches += 1;
            s += self.t.color_switch as f64;
        }
        if self.radius != Some(radius) {
            self.radius = Some(radius);
            self.e.brush_switches += 1;
            s += self.t.brush_switch as f64;
        }
        self.e.switch_s += s;
        s
    }

    fn stroke(&mut self, pts: &[Pt]) -> f64 {
        self.e.brush_px += pts.windows(2).map(|seg| dist2(seg[0], seg[1]).sqrt() as f64).sum::<f64>();
        let s = stroke_seconds(pts, self.t);
        self.e.strokes += 1;
        self.e.vertices += pts.len();
        self.e.stroke_s += s;
        s
    }

    fn finish(mut self) -> Estimate {
        self.e.seconds = self.e.stroke_s + self.e.switch_s;
        self.e
    }
}

/// Estimated seconds to paint one stroke: the waits around it plus one per move (long
/// segments split every `max_segment_px` when that's set).
pub fn stroke_seconds(pts: &[Pt], t: &TimingCfg) -> f64 {
    let moves: f64 = pts
        .windows(2)
        .map(|seg| {
            let len = dist2(seg[0], seg[1]).sqrt() as f64;
            if t.max_segment_px > 0.0 { (len / t.max_segment_px as f64).ceil().max(1.0) } else { 1.0 }
        })
        .sum();
    let ms = t.travel_ms as f64 + t.down_ms as f64 + t.up_ms as f64 + t.vertex_ms as f64 * moves;
    ms / 1000.0
}

/// Total estimate plus a per-layer breakdown (layers sum to the total).
pub fn estimate(plan: &Plan, t: &TimingCfg) -> (Estimate, Vec<LayerEstimate>) {
    let mut clock = Clock::new(t);
    let mut layers: Vec<LayerEstimate> = Vec::new();
    for step in &plan.steps {
        if layers.last().is_none_or(|l| l.color != step.color) {
            layers.push(LayerEstimate { color: step.color, strokes: 0, radii: Vec::new(), seconds: 0.0 });
        }
        let mut s = clock.select(step.color, step.radius) + clock.look(step.brush, step.opacity);
        for st in &step.strokes {
            s += clock.stroke(st);
        }
        let l = layers.last_mut().unwrap();
        l.strokes += step.strokes.len();
        l.radii.push(step.radius);
        l.seconds += s;
    }
    (clock.finish(), layers)
}

/// Seconds left to paint `plan` from stroke `from_stroke` of step `from_step` on. The first
/// step's settings count again, as a resumed paint types them again.
pub fn remaining(plan: &Plan, t: &TimingCfg, from_step: usize, from_stroke: usize) -> f64 {
    let mut clock = Clock::new(t);
    for (si, step) in plan.steps.iter().enumerate().skip(from_step) {
        clock.select(step.color, step.radius);
        clock.look(step.brush, step.opacity);
        let skip = if si == from_step { from_stroke } else { 0 };
        for st in step.strokes.iter().skip(skip) {
            clock.stroke(st);
        }
    }
    clock.finish().seconds
}

/// What a dot-matrix painter does: one color at a time, row by row, every run of that
/// color as its own line with the smallest brush. Same target (no dithering), same
/// timing model, so the comparison is apples to apples.
pub fn baseline_rows(target: &[u16], start: &[u16], w: usize, h: usize, ncolors: usize, radius: f32, t: &TimingCfg) -> Estimate {
    let mut need = vec![0usize; ncolors];
    for i in 0..w * h {
        if start[i] != target[i] {
            need[target[i] as usize] += 1;
        }
    }
    let mut order: Vec<usize> = (0..ncolors).filter(|&c| need[c] > 0).collect();
    order.sort_by(|&a, &b| need[b].cmp(&need[a]));
    let mut clock = Clock::new(t);
    let paint = |i: usize, c: usize| target[i] as usize == c && start[i] != target[i];
    for c in order {
        clock.select(c, radius);
        for y in 0..h {
            let mut x = 0;
            while x < w {
                if !paint(y * w + x, c) {
                    x += 1;
                    continue;
                }
                let s = x;
                while x < w && paint(y * w + x, c) {
                    x += 1;
                }
                let run = if x - 1 == s {
                    vec![[s as f32, y as f32]]
                } else {
                    vec![[s as f32, y as f32], [(x - 1) as f32, y as f32]]
                };
                clock.stroke(&run);
            }
        }
    }
    clock.finish()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::planner::{BrushKind::*, Step};

    #[test]
    fn brush_type_and_opacity_changes_cost_time() {
        let t = TimingCfg {
            travel_ms: 0.0,
            down_ms: 0.0,
            up_ms: 0.0,
            vertex_ms: 0.0,
            max_segment_px: 0.0,
            color_switch: 1.0,
            brush_switch: 0.5,
            kind_switch: 0.25,
            opacity_switch: 0.5,
        };
        let st = |color, radius, opacity, brush| Step { color, radius, opacity, brush, strokes: vec![vec![[0.0, 0.0]]] };
        let steps = vec![
            st(0, 8.0, 1.0, Hard),
            st(1, 8.0, 0.1, Soft), // colour, type, opacity
            st(2, 8.0, 0.1, Soft), // colour
            st(2, 4.0, 0.3, Soft), // size, opacity
            st(1, 4.0, 1.0, Hard), // colour, type, opacity
        ];
        let plan = Plan { width: 1, height: 1, palette: vec![], order: vec![], steps, unpainted_pixels: 0 };
        let (e, layers) = estimate(&plan, &t);
        assert_eq!((e.color_switches, e.brush_switches, e.kind_switches, e.opacity_switches), (4, 2, 2, 3));
        // 4 colours, 2 sizes at 0.5, 2 types at 0.25, 3 opacities at 0.5.
        assert!((e.switch_s - 7.0).abs() < 1e-9);
        assert!((layers.iter().map(|l| l.seconds).sum::<f64>() - e.seconds).abs() < 1e-9);
    }

    #[test]
    fn remaining_time_counts_only_what_is_left() {
        let t = TimingCfg {
            travel_ms: 0.0,
            down_ms: 0.0,
            up_ms: 0.0,
            vertex_ms: 1000.0,
            max_segment_px: 0.0,
            color_switch: 1.0,
            brush_switch: 0.0,
            kind_switch: 0.0,
            opacity_switch: 0.0,
        };
        let line = vec![[0.0, 0.0], [1.0, 0.0]];
        let st = |color| Step { color, radius: 1.0, opacity: 1.0, brush: Hard, strokes: vec![line.clone(); 3] };
        let plan = Plan { width: 1, height: 1, palette: vec![], order: vec![], steps: vec![st(0), st(1)], unpainted_pixels: 0 };
        let full = estimate(&plan, &t).0.seconds;
        assert!((remaining(&plan, &t, 0, 0) - full).abs() < 1e-9);
        // Step 1 from its second stroke: its colour again, then two strokes.
        assert!((remaining(&plan, &t, 1, 1) - 3.0).abs() < 1e-9);
        assert_eq!(remaining(&plan, &t, 2, 0), 0.0);
    }
}
