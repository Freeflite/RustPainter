// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! Paints a neon plan in the editor: for each frame, show it (and copy the previous one
//! into it if the plan says so), then each step's tool, size and colour, then its
//! strokes. A pause mid-stroke sets everything again and redoes the stroke.

use super::check;
use super::controls::NeonControls;
use super::sign::Grid;
use crate::calib::probe::Probe;
use crate::game::driver::Driver;
use crate::paint::mapping::subdivide;
use crate::paint::progress::Progress;
use crate::paint::{draw_stroke, AFTER_UI_SETTLE_MS};
use anyhow::Result;
use rustpainter_core::estimate::stroke_seconds;
use rustpainter_core::geom::Pt;
use rustpainter_core::neon::{NeonFrame, NeonPlan, NeonStep, NeonTool};
use std::path::Path;
use rustpainter_core::profile::Profile;

/// Where to start, or where painting stopped.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct NeonPosition {
    pub frame: usize,
    pub step: usize,
    pub stroke: usize,
}

impl NeonPosition {
    fn before(&self, frame: usize, step: usize, stroke: usize) -> bool {
        (frame, step, stroke) < (self.frame, self.step, self.stroke)
    }

    pub fn is_start(&self) -> bool {
        *self == NeonPosition::default()
    }
}

/// Painting stopped before the end.
pub struct NeonInterrupted {
    pub at: NeonPosition,
    pub error: anyhow::Error,
}

/// Every stroke of the plan with its frame, step and stroke indices.
fn all_strokes(plan: &NeonPlan) -> impl Iterator<Item = (usize, usize, usize, &Vec<Pt>)> {
    plan.frames.iter().enumerate().flat_map(|(fi, f)| {
        f.steps.iter().enumerate().flat_map(move |(si, s)| s.strokes.iter().enumerate().map(move |(ki, st)| (fi, si, ki, st)))
    })
}

/// Paints `plan` from `from`, checking each frame once painted, adding what it set to
/// `log`. Returns the seconds spent.
#[allow(clippy::too_many_arguments)]
pub fn paint(
    plan: &NeonPlan,
    prof: &Profile,
    grid: &Grid,
    d: &mut Driver,
    ctl: &mut NeonControls,
    from: NeonPosition,
    look: &Look,
    log: &mut Vec<String>,
) -> Result<f64, NeonInterrupted> {
    let fail = |at: NeonPosition| move |error: anyhow::Error| NeonInterrupted { at, error };
    let est = |st: &Vec<Pt>| stroke_seconds(st, &prof.timing);
    let total: f64 = all_strokes(plan).map(|s| est(s.3)).sum();
    let done: f64 = all_strokes(plan).filter(|s| from.before(s.0, s.1, s.2)).map(|s| est(s.3)).sum();
    let count = all_strokes(plan).count();
    let done_count = all_strokes(plan).filter(|s| from.before(s.0, s.1, s.2)).count();
    let mut progress = Progress::new(total, done, count, done_count);
    let steps_total: usize = plan.frames.iter().map(|f| f.steps.len()).sum();
    let mut steps_before: usize = plan.frames[..from.frame.min(plan.frames.len())].iter().map(|f| f.steps.len()).sum();
    // Longest drag between waits, in screen px (the profile counts it in its own cells).
    let max_seg = prof.timing.max_segment_px * prof.canvas.cell_px.max(1.0);

    for (fi, frame) in plan.frames.iter().enumerate().skip(from.frame) {
        let first_step = if fi == from.frame { from.step } else { 0 };
        let at = NeonPosition { frame: fi, step: first_step, stroke: 0 };
        ctl.frame(d, fi).map_err(fail(at))?;
        if frame.copy_previous && first_step == 0 && (fi != from.frame || from.stroke == 0) {
            ctl.copy_previous(d).map_err(fail(at))?;
        }
        log.push(format!("frame {}: {}", fi + 1, if frame.copy_previous { "copied the frame before" } else { "painted fresh" }));
        for (si, step) in frame.steps.iter().enumerate().skip(first_step) {
            let first = if fi == from.frame && si == from.step { from.stroke } else { 0 };
            let at = NeonPosition { frame: fi, step: si, stroke: first };
            set_up_steadily(d, ctl, fi, step).map_err(fail(at))?;
            log.push(format!("frame {} step {si}: {}, {} strokes", fi + 1, describe(step), step.strokes.len()));
            for (ki, stroke) in step.strokes.iter().enumerate().skip(first) {
                let at = NeonPosition { frame: fi, step: si, stroke: ki };
                let pts: Vec<(i32, i32)> = stroke.iter().map(|&p| grid.point(p)).collect();
                let pts = subdivide(&pts, max_seg);
                let mut settle = if ki == first { AFTER_UI_SETTLE_MS } else { 0.0 };
                loop {
                    draw_stroke(d, &pts, &prof.timing, prof.ui.dab_wiggle, settle).map_err(fail(at))?;
                    if !d.take_paused() {
                        break;
                    }
                    log.push(format!("frame {} step {si}: paused at stroke {ki}, settings re-applied and stroke redone", fi + 1));
                    set_up_steadily(d, ctl, fi, step).map_err(fail(at))?;
                    settle = AFTER_UI_SETTLE_MS;
                }
                progress.stroke_done(steps_before + si, steps_total, est(stroke));
            }
        }
        steps_before += frame.steps.len();
        let at = NeonPosition { frame: fi, step: frame.steps.len(), stroke: 0 };
        check_frame(d, ctl, grid, prof, fi, frame, look, log).map_err(fail(at))?;
    }
    Ok(progress.elapsed())
}

/// Where the per-frame check keeps its captures, and the screen size (for parking the
/// mouse off the sign while capturing).
pub struct Look<'a> {
    pub out: &'a Path,
    pub screen: (u32, u32),
}

/// Screenshots the finished frame, compares it with the plan and fixes gaps and stray
/// marks (twice at most). Keeps the final capture as `neon_frame<N>.png`.
#[allow(clippy::too_many_arguments)]
fn check_frame(d: &mut Driver, ctl: &mut NeonControls, grid: &Grid, prof: &Profile, fi: usize, frame: &NeonFrame, look: &Look, log: &mut Vec<String>) -> Result<()> {
    let probe = Probe::new(grid.mesh, look.screen);
    let planned = frame.result.iter().filter(|c| c.is_some()).count();
    let max_seg = prof.timing.max_segment_px * prof.canvas.cell_px.max(1.0);
    let mut shot = probe.snap(d)?;
    for round in 0..2 {
        let seen = check::compare(&check::lit_cells(&shot, grid), &frame.result, grid);
        let (missing, stray) = seen.counts();
        let label = if round == 0 { "check" } else { "after fixing" };
        log.push(format!("frame {} {label}: {missing} cells missing, {stray} stray", fi + 1));
        if missing + stray == 0 {
            break;
        }
        // Far off the plan means the view changed (another frame, moved, the lightbulb),
        // not a few missed spots: leave it alone.
        if missing + stray > (planned / 4).max(40) {
            log.push(format!("frame {}: too different from the plan to fix; left as it is", fi + 1));
            break;
        }
        if round == 1 {
            break;
        }
        for step in check::fixes(&seen, &frame.result, grid) {
            set_up_steadily(d, ctl, fi, &step)?;
            for st in &step.strokes {
                let pts = subdivide(&st.iter().map(|&p| grid.point(p)).collect::<Vec<_>>(), max_seg);
                draw_stroke(d, &pts, &prof.timing, prof.ui.dab_wiggle, AFTER_UI_SETTLE_MS)?;
            }
        }
        shot = probe.snap(d)?;
    }
    let file = look.out.join(format!("neon_frame{}.png", fi + 1));
    if let Err(e) = shot.save(&file) {
        log.push(format!("couldn't save {}: {e}", file.display()));
    }
    Ok(())
}

/// Sets the step's tool, size and colour, from scratch again if a pause interrupted it
/// (clicks may have gone to another window, or the frame may have changed).
fn set_up_steadily(d: &mut Driver, ctl: &mut NeonControls, frame: usize, step: &NeonStep) -> Result<()> {
    loop {
        ctl.tool(d, step.tool)?;
        ctl.size(d, step.size)?;
        if step.tool == NeonTool::Brush {
            ctl.color(d, step.color)?;
        }
        if !d.take_paused() {
            return Ok(());
        }
        ctl.forget();
        ctl.frame(d, frame)?;
    }
}

fn describe(step: &NeonStep) -> String {
    let [r, g, b] = step.color;
    match step.tool {
        NeonTool::Brush => format!("brush size {}, colour #{r:02X}{g:02X}{b:02X}", step.size + 1),
        NeonTool::Eraser => format!("eraser size {}", step.size + 1),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn positions_order_by_frame_then_step_then_stroke() {
        let p = NeonPosition { frame: 1, step: 2, stroke: 3 };
        assert!(p.before(0, 9, 9) && p.before(1, 1, 9) && p.before(1, 2, 2));
        assert!(!p.before(1, 2, 3) && !p.before(2, 0, 0));
        assert!(NeonPosition::default().is_start() && !p.is_start());
    }
}
