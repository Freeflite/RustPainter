// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! What glazes cost and what they must earn: paint time from the same model as
//! `estimate`, and the error reduction a second of painting has to buy.

use crate::estimate::stroke_seconds;
use crate::geom::Pt;
use crate::planner::{BrushKind, Step};
use crate::profile::TimingCfg;

/// The calibrated profile's timing (`profiles/calibrated.toml`), used when the blend
/// settings don't carry the profile's own.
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

/// The UI settings of a step: changing any of them costs time.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Look {
    pub color: usize,
    pub radius: f32,
    pub kind: BrushKind,
    pub opacity: f32,
}

impl From<&Step> for Look {
    fn from(s: &Step) -> Self {
        Self { color: s.color, radius: s.radius, kind: s.brush, opacity: s.opacity }
    }
}

pub struct Price {
    pub timing: TimingCfg,
    /// Error reduction (summed Oklab distance over pixels) one second must buy.
    pub per_second: f32,
}

impl Price {
    /// Seconds to paint one stroke.
    pub fn stroke(&self, pts: &[Pt]) -> f32 {
        stroke_seconds(pts, &self.timing) as f32
    }

    /// Seconds to paint a straight two-point stroke (the usual glaze row).
    pub fn row(&self) -> f32 {
        self.stroke(&[[0.0, 0.0], [1.0, 0.0]])
    }

    /// Extra UI seconds for putting a step that looks like `mid` between `prev` and `next`.
    pub fn insert(&self, prev: Option<Look>, mid: Look, next: Option<Look>) -> f32 {
        self.switch(prev, Some(mid)) + self.switch(Some(mid), next) - self.switch(prev, next)
    }

    /// Seconds to change the UI from `prev` to `next`, as `estimate` counts it.
    pub fn switch(&self, prev: Option<Look>, next: Option<Look>) -> f32 {
        let (Some(p), Some(next)) = (prev, next) else { return 0.0 };
        let t = &self.timing;
        let mut s = 0.0;
        if p.color != next.color {
            s += t.color_switch;
        }
        let changed = |d: bool, secs: f32| if d { secs } else { 0.0 };
        s + changed(p.radius != next.radius, t.brush_switch)
            + changed(p.kind != next.kind, t.kind_switch)
            + changed(p.opacity != next.opacity, t.opacity_switch)
    }
}
