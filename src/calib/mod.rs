// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! Calibration: paints the canvas black, then white and yellow test marks on it, and
//! measures them to learn how the game responds (hex field format, brush size units,
//! how fast it takes mouse input, how opacity behaves).

mod dab;
pub mod grid;
mod hex;
pub mod measure;
mod opacity;
pub mod output;
mod prime;
pub mod probe;
mod segment;
mod session;
mod size;
mod timing;

pub use session::Calibration;

use crate::game::controls::Controls;
use crate::game::driver::Driver;
use crate::game::layout::{BrushType, Tool};
use crate::game::rect::ScreenRect;
use anyhow::Result;
use image::RgbImage;
use probe::Probe;
use session::Session;

/// Test lines are drawn this thick (radius in screen px).
const LINE_RADIUS: f32 = 2.5;

/// Runs every test; returns the measurements and a final screenshot of the canvas.
pub fn run(d: &mut Driver, ctl: &mut Controls, canvas: ScreenRect, screen: (u32, u32), spacing: f32) -> Result<(Calibration, RgbImage)> {
    let mut s = Session::new(d, ctl, Probe::new(canvas, screen));
    s.say(format!("Selecting the brush tool, hard round brush, opacity 1, spacing {spacing}"));
    s.ctl.select_tool(s.d, Tool::Brush)?;
    s.ctl.select_brush(s.d, BrushType::Hard)?;
    s.ctl.set_opacity(s.d, 1.0)?;
    s.ctl.set_spacing(s.d, spacing)?;

    s.say("1/6 Colour field");
    let hex_prefix = hex::run(&mut s)?;
    prime::run(&mut s)?;
    s.say("2/6 Brush sizes");
    let fit = size::run(&mut s)?;
    let line_size = fit.size_for_radius(LINE_RADIUS).max(fit.smallest_size);
    let line_r = fit.radius_for_size(line_size);
    s.say("3/6 Long strokes");
    let max_segment_px = segment::run(&mut s, line_size, line_r)?;
    s.say("4/6 Moving between strokes");
    let edge_ms = timing::between_strokes(&mut s, line_size, line_r, fit.wiggle)?;
    s.say("5/6 Stroke corners");
    let vertex_ms = timing::corners(&mut s, line_size, line_r)?;
    s.say("6/6 Opacity");
    let opacity_builds_up = opacity::builds_up(&mut s, |r| fit.size_for_radius(r).max(fit.smallest_size))?;

    let snap = s.probe.snap(s.d)?;
    let (color_switch_s, brush_switch_s) = s.switch_times();
    let cal = Calibration {
        canvas,
        hex_prefix,
        size: fit,
        max_segment_px,
        edge_ms,
        vertex_ms,
        color_switch_s,
        brush_switch_s,
        opacity_builds_up,
        lines: s.lines,
        marks: s.marks,
    };
    Ok((cal, snap))
}
