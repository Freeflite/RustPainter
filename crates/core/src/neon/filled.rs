// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! Filled style: the regular planner (`crate::planner`) paints a frame, with "off" as one
//! more palette colour that only the eraser paints. On a blank frame no cell is lit that
//! should be off, so the eraser never comes up and off cells are never "allowed" to any
//! colour (no spill onto them, except the planner's last-resort thin-line pass). On a
//! copied frame the eraser clears what went dark.

use super::{NeonBrushes, NeonStep, NeonTool};
use crate::color::Rgb;
use crate::geom::Tip;
use crate::planner::{plan, PlanInput};
use crate::profile::PlannerCfg;

/// Steps that turn `start` into `target` (palette indices, `palette.len()` = off).
pub(super) fn plan_steps(target: &[u16], start: &[u16], w: usize, h: usize, palette: &[Rgb], brushes: &NeonBrushes) -> Vec<NeonStep> {
    if w == 0 || h == 0 || target == start {
        return Vec::new();
    }
    let off = palette.len();
    let mut pal = palette.to_vec();
    pal.push([0, 0, 0]);
    let cfg = planner_cfg();
    let p = plan(&PlanInput {
        width: w,
        height: h,
        target,
        palette: &pal,
        start,
        radii: &brushes.radii,
        opacity: 1.0,
        spill: 0.0,
        cfg: &cfg,
        tip: Tip::Round,
    });
    p.steps
        .into_iter()
        .map(|s| {
            let eraser = s.color == off;
            NeonStep {
                tool: if eraser { NeonTool::Eraser } else { NeonTool::Brush },
                size: size_index(&brushes.radii, s.radius),
                color: if eraser { [0, 0, 0] } else { palette[s.color] },
                strokes: s.strokes,
            }
        })
        .collect()
}

/// The planner settings neon uses: the regular defaults (grid cells play the part of
/// canvas pixels).
pub(super) fn planner_cfg() -> PlannerCfg {
    PlannerCfg::default()
}

/// Which of the 4 sizes a radius is (the nearest one).
pub(super) fn size_index(radii: &[f32; 4], r: f32) -> usize {
    (0..4).min_by(|&a, &b| (radii[a] - r).abs().total_cmp(&(radii[b] - r).abs())).unwrap_or(0)
}
