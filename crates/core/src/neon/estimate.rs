// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! Paint time for neon plans, using the regular stroke timing (`crate::estimate`).
//!
//! On top of the strokes: a tool change is one click (`kind_switch`), a size change
//! `brush_switch`, a colour change `color_switch` (brush steps only: the eraser ignores
//! colour), and every frame after the first a frame-button click plus, when copying, the
//! COPY PREVIOUS FRAME click (each about one `brush_switch`). Tool, size and colour carry
//! over from frame to frame. Stroke points are grid cells, so `max_segment_px` is read
//! in cells.

use super::{NeonPlan, NeonStep, NeonTool};
use crate::color::Rgb;
use crate::estimate::stroke_seconds;
use crate::profile::TimingCfg;

/// Timing used when the caller has none: the calibrated sign editor's.
pub fn default_timing() -> TimingCfg {
    TimingCfg {
        travel_ms: 12.0,
        down_ms: 12.0,
        up_ms: 12.0,
        vertex_ms: 45.0,
        max_segment_px: 0.0,
        color_switch: 0.72,
        brush_switch: 0.66,
        kind_switch: 0.15,
        opacity_switch: 0.65,
    }
}

/// Running editor state while painting frame after frame.
#[derive(Clone)]
pub(super) struct Clock<'a> {
    t: &'a TimingCfg,
    tool: NeonTool,
    size: Option<usize>,
    color: Option<Rgb>,
}

impl<'a> Clock<'a> {
    /// The editor starts with the brush, size and colour unknown.
    pub(super) fn new(t: &'a TimingCfg) -> Self {
        Clock { t, tool: NeonTool::Brush, size: None, color: None }
    }

    /// Seconds to switch to frame `index` (copying the previous one when `copy`) and
    /// paint `steps`.
    pub(super) fn frame(&mut self, index: usize, copy: bool, steps: &[NeonStep]) -> f64 {
        let t = self.t;
        let mut s = 0.0;
        if index > 0 {
            s += t.brush_switch as f64 * if copy { 2.0 } else { 1.0 };
        }
        for st in steps {
            if st.tool != self.tool {
                self.tool = st.tool;
                s += t.kind_switch as f64;
            }
            if self.size != Some(st.size) {
                self.size = Some(st.size);
                s += t.brush_switch as f64;
            }
            if st.tool == NeonTool::Brush && self.color != Some(st.color) {
                self.color = Some(st.color);
                s += t.color_switch as f64;
            }
            s += st.strokes.iter().filter(|p| !p.is_empty()).map(|p| stroke_seconds(p, t)).sum::<f64>();
        }
        s
    }
}

pub(super) fn seconds(plan: &NeonPlan, t: &TimingCfg) -> f64 {
    let mut clock = Clock::new(t);
    plan.frames.iter().enumerate().map(|(k, f)| clock.frame(k, k > 0 && f.copy_previous, &f.steps)).sum()
}
