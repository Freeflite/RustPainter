// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! Plans a neon sign's frames on its grid and estimates the paint time with this PC's
//! timing.

use super::sign::Grid;
use image::RgbaImage;
use rustpainter_core::neon::{self, NeonCfg, NeonPlan, NeonStyle};
use rustpainter_core::profile::{Profile, TimingCfg};

/// A finished neon plan and what it was made from.
pub struct NeonPlanned {
    pub plan: NeonPlan,
    pub grid: Grid,
    /// The frames as planned (fitted to the grid), for showing next to the result.
    pub fitted: Vec<RgbaImage>,
    pub est_secs: f64,
}

/// `frames` at the sign's shape, any size (see `frames::build`). `text`: the frames are
/// lettering, which always looks best as tubes unless filled shapes are asked for.
pub fn plan(frames: &[RgbaImage], grid: &Grid, cfg: &NeonCfg, prof: &Profile, text: bool) -> NeonPlanned {
    let fitted: Vec<RgbaImage> = frames.iter().map(|f| neon::fit(f, grid.w, grid.h, grid.aspect())).collect();
    let timing = timing_in_cells(prof, grid);
    // Lines (lettering, line art, outlines) are traced on the full-size frames and
    // painted as smooth tubes; filled shapes are planned on the grid.
    let tubes = match cfg.style {
        NeonStyle::Outline => true,
        NeonStyle::Filled => false,
        NeonStyle::Auto => text || neon::auto_style(&fitted, cfg) == NeonStyle::Outline,
    };
    let plan = if tubes {
        neon::plan_tubes(frames, grid.w, grid.h, &grid.brushes, cfg)
    } else {
        // This PC's timing decides whether each later frame copies the one before or
        // starts fresh.
        neon::plan_with_timing(&fitted, &grid.brushes, cfg, &timing)
    };
    let est_secs = neon::estimate(&plan, &timing);
    NeonPlanned { plan, grid: *grid, fitted, est_secs }
}

/// The profile's timing with lengths in neon grid cells (the profile counts them in its
/// own canvas cells), for estimates.
pub fn timing_in_cells(prof: &Profile, grid: &Grid) -> TimingCfg {
    let mut t = prof.timing.clone();
    let screen_px = t.max_segment_px * prof.canvas.cell_px.max(1.0);
    t.max_segment_px = screen_px / grid.px(1.0).max(1e-3);
    t
}

/// Estimated seconds left from `from` (frames and steps before it count as done).
pub fn remaining(p: &NeonPlanned, prof: &Profile, from: super::paint::NeonPosition) -> f64 {
    if from.is_start() {
        return p.est_secs;
    }
    let mut rest = p.plan.clone();
    rest.frames.drain(..from.frame.min(rest.frames.len()));
    if let Some(f) = rest.frames.first_mut() {
        f.copy_previous = false;
        f.steps.drain(..from.step.min(f.steps.len()));
        if let Some(s) = f.steps.first_mut() {
            s.strokes.drain(..from.stroke.min(s.strokes.len()));
        }
    }
    neon::estimate(&rest, &timing_in_cells(prof, &p.grid))
}
