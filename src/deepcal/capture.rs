// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! Paints one sheet in the game: the ground over the whole canvas, the base colours,
//! then the tests (sorted so settings change as little as possible), with a screenshot
//! after each phase. Every UI change and stroke is timed. If the game loses focus part
//! way (the driver pauses), the sheet is painted again from a clean canvas.

use super::spec::{Brush, Settings, Sheet, Test};
use super::store::SheetLog;
use crate::calib::probe::Probe;
use crate::game::controls::Controls;
use crate::game::driver::Driver;
use crate::game::layout::Tool;
use anyhow::Result;
use rustpainter_core::profile::TimingCfg;
use std::fs;
use std::path::Path;
use std::time::Instant;

/// Brush radius (screen px) and row spacing for painting the ground.
const GROUND_R: f32 = 40.0;
/// Rough UI costs for the dry run's estimate, in seconds.
const BRUSH_S: f32 = 0.15;
const FIELD_S: f32 = 0.55;
const COLOR_S: f32 = 0.9;
const SNAP_S: f32 = 0.3;

/// Waits around strokes: the calibrated ones, but never short, so no mark is lost.
#[derive(Debug, Clone, Copy)]
pub struct Waits {
    pub travel_ms: f32,
    pub down_ms: f32,
    pub up_ms: f32,
    pub vertex_ms: f32,
    /// Before the first stroke after a UI change.
    pub settle_ms: f32,
    /// Between clicks on the same spot.
    pub repeat_ms: f32,
}

impl Waits {
    pub fn from(t: &TimingCfg) -> Self {
        Self { travel_ms: t.travel_ms.max(30.0), down_ms: t.down_ms.max(30.0), up_ms: t.up_ms.max(30.0), vertex_ms: t.vertex_ms.max(50.0), settle_ms: 150.0, repeat_ms: 80.0 }
    }

    fn stroke_s(&self, points: usize, settle: bool) -> f32 {
        let first = if settle { self.settle_ms } else { self.travel_ms };
        (first + self.down_ms + self.up_ms + self.vertex_ms * points.saturating_sub(1) as f32) / 1000.0
    }
}

pub enum Outcome {
    Done(SheetLog),
    /// Interrupted by a pause: paint the sheet again.
    Redo,
}

/// Everything needed to paint sheets.
pub struct Rig<'a> {
    pub d: &'a mut Driver,
    pub ctl: &'a mut Controls,
    pub probe: &'a Probe,
    pub waits: Waits,
    /// SIZE to type for a brush radius in screen px.
    pub size_for: &'a dyn Fn(f32) -> f32,
    /// The usual Spacing value (for the ground and base colours).
    pub spacing: f32,
    last: Option<Settings>,
}

/// The tests in painting order, and the base colours (square fills) before them.
pub fn order(sheet: &Sheet) -> (Vec<&Test>, Vec<&Test>) {
    let mut bases: Vec<&Test> = sheet.tests.iter().filter(|t| t.under.is_some()).collect();
    bases.sort_by_key(|t| (t.under, t.id));
    let mut tests: Vec<&Test> = sheet.tests.iter().collect();
    tests.sort_by_key(|t| (t.set.order_key(), t.id));
    (bases, tests)
}

/// Settings for painting a base colour over a whole cell.
fn base_settings(t: &Test, size_for: &dyn Fn(f32) -> f32, spacing: f32) -> Settings {
    Settings::new(Brush::Square, size_for(t.cell[2] as f32 / 2.0 - 1.0), 1.0, spacing, t.under.unwrap_or_default())
}

/// The ground drag: rows across the canvas (`w` x `h` px), top to bottom.
fn ground_path(w: i32, h: i32) -> Vec<[i32; 2]> {
    let step = GROUND_R as i32;
    let mut pts = Vec::new();
    let mut y = 0;
    let mut forward = true;
    loop {
        let row = y.min(h - 1);
        let (a, b) = if forward { (0, w - 1) } else { (w - 1, 0) };
        pts.extend([[a, row], [b, row]]);
        if row == h - 1 {
            break;
        }
        forward = !forward;
        y += step;
    }
    pts
}

/// Seconds the sheet should take (for the dry run).
pub fn estimate_secs(sheet: &Sheet, w: i32, h: i32, waits: &Waits, size_for: &dyn Fn(f32) -> f32, spacing: f32) -> f32 {
    let mut secs = BRUSH_S + 3.0 * FIELD_S + COLOR_S + waits.stroke_s(ground_path(w, h).len(), true) + SNAP_S;
    let mut last: Option<Settings> = None;
    let mut change = |s: Settings| {
        let t = match last {
            None => BRUSH_S + 3.0 * FIELD_S + COLOR_S,
            Some(p) => {
                let fields = [p.spacing != s.spacing, p.size != s.size, p.opacity != s.opacity].iter().filter(|&&c| c).count();
                BRUSH_S * f32::from(u8::from(p.brush != s.brush)) + FIELD_S * fields as f32 + COLOR_S * f32::from(u8::from(p.color != s.color))
            }
        };
        let changed = last != Some(s);
        last = Some(s);
        (t, changed)
    };
    let (bases, tests) = order(sheet);
    for t in &bases {
        let (c, changed) = change(base_settings(t, size_for, spacing));
        secs += c + waits.stroke_s(1, changed);
    }
    secs += if bases.is_empty() { 0.0 } else { SNAP_S };
    for t in tests {
        let (c, changed) = change(t.set);
        secs += c;
        for (k, s) in t.strokes.iter().enumerate() {
            secs += waits.stroke_s(s.len(), changed && k == 0) + if k > 0 { waits.repeat_ms / 1000.0 } else { 0.0 };
        }
    }
    secs + SNAP_S
}

impl<'a> Rig<'a> {
    pub fn new(d: &'a mut Driver, ctl: &'a mut Controls, probe: &'a Probe, waits: Waits, size_for: &'a dyn Fn(f32) -> f32, spacing: f32) -> Self {
        Self { d, ctl, probe, waits, size_for, spacing, last: None }
    }

    /// Paints `sheet`, saving its screenshots in `dir`.
    pub fn sheet(&mut self, sheet: &Sheet, dir: &Path) -> Result<Outcome> {
        fs::create_dir_all(dir)?;
        let t0 = Instant::now();
        let mut log = SheetLog::default();
        self.ctl.forget();
        self.last = None;
        self.ctl.select_tool(self.d, Tool::Brush)?;
        let c = self.probe.canvas;
        let ground = Settings::new(Brush::Hard, (self.size_for)(GROUND_R), 1.0, self.spacing, sheet.ground);
        let settle = self.apply(ground, &mut log)?;
        self.stroke(&ground_path(c.w, c.h), settle, &mut log)?;
        if self.d.take_paused() {
            return Ok(Outcome::Redo);
        }
        self.probe.snap(self.d)?.save(dir.join("ground.png"))?;

        let (bases, tests) = order(sheet);
        for t in &bases {
            let settle = self.apply(base_settings(t, self.size_for, self.spacing), &mut log)?;
            self.stroke(&[[t.cell[0] + t.cell[2] / 2, t.cell[1] + t.cell[3] / 2]], settle, &mut log)?;
            if self.d.take_paused() {
                return Ok(Outcome::Redo);
            }
        }
        if !bases.is_empty() {
            self.probe.snap(self.d)?.save(dir.join("bases.png"))?;
        }
        for t in tests {
            let mut settle = self.apply(t.set, &mut log)?;
            for (k, s) in t.strokes.iter().enumerate() {
                if k > 0 {
                    self.d.wait(self.waits.repeat_ms)?;
                }
                self.stroke(s, settle, &mut log)?;
                settle = false;
                if self.d.take_paused() {
                    return Ok(Outcome::Redo);
                }
            }
        }
        self.probe.snap(self.d)?.save(dir.join("after.png"))?;
        log.seconds = t0.elapsed().as_secs_f32();
        Ok(Outcome::Done(log))
    }

    /// Types whatever differs from the last settings, timing each change. Returns
    /// whether anything changed (the next stroke then waits for the game to settle).
    fn apply(&mut self, s: Settings, log: &mut SheetLog) -> Result<bool> {
        let p = self.last;
        let differs = |f: fn(&Settings) -> u32| p.is_none_or(|p| f(&p) != f(&s));
        let mut timed = |what: &str, rig: &mut Self, f: &dyn Fn(&mut Self) -> Result<()>| -> Result<()> {
            let t = Instant::now();
            f(rig)?;
            log.actions.push((what.to_string(), t.elapsed().as_secs_f32()));
            Ok(())
        };
        if p.is_none_or(|p| p.brush != s.brush) {
            timed("brush", self, &|r| r.ctl.select_brush(r.d, s.brush.game()))?;
        }
        if differs(|x| (x.spacing * 100.0).round() as u32) {
            timed("spacing", self, &|r| r.ctl.set_spacing(r.d, s.spacing))?;
        }
        if differs(|x| (x.size * 100.0).round() as u32) {
            timed("size", self, &|r| r.ctl.set_size(r.d, s.size))?;
        }
        if differs(|x| (x.opacity * 100.0).round() as u32) {
            timed("opacity", self, &|r| r.ctl.set_opacity(r.d, s.opacity))?;
        }
        if p.is_none_or(|p| p.color != s.color) {
            timed("color", self, &|r| r.ctl.set_color(r.d, s.color))?;
        }
        self.last = Some(s);
        Ok(p != Some(s))
    }

    /// One drag through `pts` (canvas px; one point is a click), timed.
    fn stroke(&mut self, pts: &[[i32; 2]], settle: bool, log: &mut SheetLog) -> Result<()> {
        let t0 = Instant::now();
        let (c, w) = (self.probe.canvas, self.waits);
        let at = |p: &[i32; 2]| (c.x + p[0], c.y + p[1]);
        self.d.move_to(at(&pts[0]))?;
        self.d.wait(if settle { w.settle_ms } else { w.travel_ms })?;
        self.d.press()?;
        self.d.wait(w.down_ms)?;
        for p in &pts[1..] {
            self.d.move_to(at(p))?;
            self.d.wait(w.vertex_ms)?;
        }
        self.d.release();
        self.d.wait(w.up_ms)?;
        log.actions.push((format!("stroke:{}", pts.len()), t0.elapsed().as_secs_f32()));
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ground_drag_covers_every_row() {
        let p = ground_path(100, 95);
        assert_eq!(p.first(), Some(&[0, 0]));
        assert_eq!(p.last().map(|q| q[1]), Some(94));
        assert!(p.windows(2).all(|w| (w[1][1] - w[0][1]) as f32 <= GROUND_R));
    }
}
