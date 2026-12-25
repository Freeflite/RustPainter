// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! Shared state for one calibration run: the driver, the controls, the canvas probe, and
//! what we've found so far (report lines and pass/fail marks for the debug image).

use crate::out::say;
use super::measure::Mask;
use super::probe::Probe;
use crate::game::controls::Controls;
use crate::game::driver::Driver;
use crate::game::rect::ScreenRect;
use anyhow::Result;
use std::time::Instant;

/// A tested point on the canvas (canvas-image coordinates) and whether it passed.
pub struct Mark {
    pub at: (f32, f32),
    pub ok: bool,
}

/// Everything calibration measured.
pub struct Calibration {
    pub canvas: ScreenRect,
    pub hex_prefix: String,
    pub size: super::size::SizeFit,
    pub max_segment_px: f32,
    pub edge_ms: f32,
    pub vertex_ms: f32,
    pub color_switch_s: f32,
    pub brush_switch_s: f32,
    /// None when the opacity test couldn't tell.
    pub opacity_builds_up: Option<bool>,
    pub lines: Vec<String>,
    pub marks: Vec<Mark>,
}

pub struct Session<'a> {
    pub d: &'a mut Driver,
    pub ctl: &'a mut Controls,
    pub probe: Probe,
    /// Two colors that stand out from this sign; tests alternate between them.
    pub test_colors: [[u8; 3]; 2],
    pub lines: Vec<String>,
    pub marks: Vec<Mark>,
    color_secs: Vec<f32>,
    size_secs: Vec<f32>,
}

impl<'a> Session<'a> {
    pub fn new(d: &'a mut Driver, ctl: &'a mut Controls, probe: Probe) -> Self {
        let test_colors = [[255, 255, 255], [255, 0, 255]];
        Self { d, ctl, probe, test_colors, lines: Vec::new(), marks: Vec::new(), color_secs: Vec::new(), size_secs: Vec::new() }
    }

    /// Test color `k` (alternates between the two).
    pub fn test_color(&self, k: usize) -> [u8; 3] {
        self.test_colors[k % 2]
    }

    pub fn say(&mut self, line: impl Into<String>) {
        let line = line.into();
        say!("{line}");
        self.lines.push(line);
    }

    pub fn mark(&mut self, at: (f32, f32), ok: bool) {
        self.marks.push(Mark { at, ok });
    }

    /// Sets the colour, timing how long the UI change takes.
    pub fn color(&mut self, c: [u8; 3]) -> Result<()> {
        let t = Instant::now();
        self.ctl.set_color(self.d, c)?;
        record(&mut self.color_secs, t);
        Ok(())
    }

    /// Sets the brush size, timing how long the UI change takes.
    pub fn size(&mut self, size: f32) -> Result<()> {
        let t = Instant::now();
        self.ctl.set_size(self.d, size)?;
        record(&mut self.size_secs, t);
        Ok(())
    }

    /// Paints with `paint` and returns what changed on the canvas.
    pub fn changes(&mut self, paint: impl FnOnce(&mut Driver) -> Result<()>) -> Result<Mask> {
        Ok(self.probe.changes(self.d, paint)?.0)
    }

    /// Average seconds for a colour change and a size change.
    pub fn switch_times(&self) -> (f32, f32) {
        let avg = |v: &Vec<f32>, default: f32| if v.is_empty() { default } else { v.iter().sum::<f32>() / v.len() as f32 };
        (avg(&self.color_secs, 0.6), avg(&self.size_secs, 0.4))
    }
}

/// Only real changes count (unchanged settings are skipped almost instantly).
fn record(v: &mut Vec<f32>, t: Instant) {
    let s = t.elapsed().as_secs_f32();
    if s > 0.05 {
        v.push(s);
    }
}
