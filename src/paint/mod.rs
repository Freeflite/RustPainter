// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! The auto-painter: replays a plan in the sign editor, setting colour and brush size for
//! each step and dragging every stroke.

use crate::out::say;
pub mod check;
pub mod mapping;
mod pace;
pub mod texels;
pub mod progress;
pub mod verify;

use crate::game::controls::Controls;
use crate::game::driver::Driver;
use crate::game::layout::{BrushType, Tool};
use anyhow::Result;
use mapping::{subdivide, CanvasMap};
use pace::Pace;
use progress::Progress;
use rustpainter_core::color::{parse_hex, to_hex};
use rustpainter_core::estimate::stroke_seconds;
use rustpainter_core::geom::Pt;
use rustpainter_core::planner::{BrushKind, Plan, Step};
use rustpainter_core::profile::{Profile, TimingCfg};

/// After clicking and typing in the controls, the first press on the canvas needs the
/// game to have caught up with the mouse first, or the whole stroke is lost.
pub const AFTER_UI_SETTLE_MS: f32 = 150.0;

/// Where to start (or where painting stopped): step and stroke indices.
#[derive(Debug, Clone, Copy, Default)]
pub struct Position {
    pub step: usize,
    pub stroke: usize,
}

/// Painting stopped before the end.
pub struct Interrupted {
    pub at: Position,
    pub error: anyhow::Error,
}

/// Paints `plan` starting at `from`, appending what it set to `log`. Returns the seconds
/// spent painting.
pub fn paint(
    plan: &Plan,
    prof: &Profile,
    map: &CanvasMap,
    d: &mut Driver,
    ctl: &mut Controls,
    from: Position,
    log: &mut Vec<String>,
) -> Result<f64, Interrupted> {
    let fail = |at: Position| move |error: anyhow::Error| Interrupted { at, error };
    let est = |st: &Vec<Pt>| stroke_seconds(st, &prof.timing);
    let strokes = || plan.steps.iter().enumerate().flat_map(|(si, s)| s.strokes.iter().enumerate().map(move |(ki, st)| (si, ki, st)));
    let before = |&(si, ki, _): &(usize, usize, &Vec<Pt>)| si < from.step || (si == from.step && ki < from.stroke);
    let total_est: f64 = strokes().map(|(_, _, st)| est(st)).sum();
    let done_est: f64 = strokes().filter(before).map(|(_, _, st)| est(st)).sum();
    let mut progress = Progress::new(total_est, done_est, strokes().count(), strokes().filter(before).count());

    prepare(d, ctl, prof).map_err(fail(from))?;
    let mut pace = Pace::new(&prof.timing);
    for (si, step) in plan.steps.iter().enumerate().skip(from.step) {
        let first = if si == from.step { from.stroke } else { 0 };
        let line = set_up_steadily(d, ctl, prof, map, plan, step).map_err(fail(Position { step: si, stroke: first }))?;
        log.push(format!("step {si}: {line}, {} strokes", step.strokes.len()));
        if let Some(note) = pace.keep_up(d, map.screen()).map_err(fail(Position { step: si, stroke: first }))? {
            say!("{note}");
            log.push(format!("step {si}: {note}"));
        }
        for (ki, stroke) in step.strokes.iter().enumerate().skip(first) {
            let at = Position { step: si, stroke: ki };
            let pts: Vec<(i32, i32)> = stroke.iter().map(|&p| map.point(p)).collect();
            let pts = subdivide(&pts, prof.timing.max_segment_px * map.radius(1.0));
            let mut settle = if ki == first { AFTER_UI_SETTLE_MS } else { 0.0 };
            loop {
                draw_stroke(d, &pts, pace.timing(), prof.ui.dab_wiggle, settle).map_err(fail(at))?;
                if !d.take_paused() {
                    break;
                }
                // Paused mid-stroke: put the settings back and paint the stroke again.
                log.push(format!("step {si}: paused at stroke {ki}, settings re-applied and stroke redone"));
                set_up_steadily(d, ctl, prof, map, plan, step).map_err(fail(at))?;
                settle = AFTER_UI_SETTLE_MS;
            }
            progress.stroke_done(si, plan.steps.len(), est(stroke));
        }
    }
    say!();
    Ok(progress.elapsed())
}

/// Brush tool, hard round brush, configured spacing.
fn prepare(d: &mut Driver, ctl: &mut Controls, prof: &Profile) -> Result<()> {
    ctl.select_tool(d, Tool::Brush)?;
    ctl.select_brush(d, BrushType::Hard)?;
    ctl.set_spacing(d, prof.brush.spacing)
}

/// `set_up_step`, repeated from scratch if a pause interrupted it (typing may have gone
/// to the other window).
fn set_up_steadily(d: &mut Driver, ctl: &mut Controls, prof: &Profile, map: &CanvasMap, plan: &Plan, step: &Step) -> Result<String> {
    loop {
        let line = set_up_step(d, ctl, prof, map, plan, step)?;
        if !d.take_paused() {
            return Ok(line);
        }
        ctl.forget();
        ctl.set_spacing(d, prof.brush.spacing)?;
    }
}

/// Sets colour, size and opacity for a step; returns a log line (including what the
/// preview swatch showed, and whether that looks like the typed colour).
fn set_up_step(d: &mut Driver, ctl: &mut Controls, prof: &Profile, map: &CanvasMap, plan: &Plan, step: &Step) -> Result<String> {
    let color = parse_hex(&plan.palette[step.color])?;
    let brush = game_brush(step.brush);
    ctl.select_brush(d, brush)?;
    let seen = ctl.set_color_logged(d, color)?;
    // The size mapping is the hard brush's: others reach further or less far.
    let size = prof.brush.size_for_radius(map.radius(step.radius) / step.brush.model().reach);
    ctl.set_size(d, size)?;
    ctl.set_opacity(d, step.opacity)?;
    let verdict = if ctl.preview_matches(seen, color) { "looks right" } else { "looks off" };
    Ok(format!(
        "{brush:?} brush, colour {} (preview showed {}, {verdict}), size {size:.2}, opacity {:.2}",
        to_hex(color),
        to_hex(seen),
        step.opacity
    ))
}

fn game_brush(kind: BrushKind) -> BrushType {
    match kind {
        BrushKind::Hard => BrushType::Hard,
        BrushKind::Soft => BrushType::Soft,
        BrushKind::Square => BrushType::Square,
        BrushKind::Medium => BrushType::Medium,
        BrushKind::Rough => BrushType::Rough,
        BrushKind::SplatterA => BrushType::SplatterA,
        BrushKind::SplatterB => BrushType::SplatterB,
    }
}

pub fn draw_stroke(d: &mut Driver, pts: &[(i32, i32)], t: &TimingCfg, wiggle: bool, settle_ms: f32) -> Result<()> {
    let start = pts[0];
    d.move_to(start)?;
    d.wait(t.travel_ms.max(settle_ms))?;
    d.press()?;
    d.wait(t.down_ms)?;
    if pts.len() == 1 && wiggle {
        d.move_to((start.0 + 1, start.1))?;
        d.wait(t.vertex_ms)?;
        d.move_to(start)?;
        d.wait(t.vertex_ms)?;
    }
    for &p in &pts[1..] {
        d.move_to(p)?;
        d.wait(t.vertex_ms)?;
    }
    d.release();
    d.wait(t.up_ms)
}
