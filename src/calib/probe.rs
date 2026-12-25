// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! Paints test marks on the canvas and captures before/after screenshots of it.
//! The cursor is parked off the canvas before every capture so the brush outline
//! doesn't show up as a change.

use super::measure::{self, Mask};
use crate::game::driver::Driver;
use crate::game::rect::ScreenRect;
use anyhow::Result;
use image::RgbImage;
use rustpainter_winio::capture;

/// Screen changes smaller than this (per channel) are ignored.
const DIFF_THRESHOLD: u8 = 40;
/// Wait after painting before capturing, so the game has rendered it.
const RENDER_WAIT_MS: f32 = 200.0;

pub struct Probe {
    pub canvas: ScreenRect,
    park: (i32, i32),
}

impl Probe {
    pub fn new(canvas: ScreenRect, screen: (u32, u32)) -> Self {
        // Park left of the canvas if there's room, otherwise below it.
        let park = if canvas.x > 60 {
            (canvas.x / 2, canvas.y + canvas.h * 3 / 4)
        } else {
            (canvas.x + canvas.w / 2, (canvas.y + canvas.h + 20).min(screen.1 as i32 - 5))
        };
        Self { canvas, park }
    }

    /// Screen point at fractions of the canvas.
    pub fn pt(&self, fx: f32, fy: f32) -> (i32, i32) {
        self.canvas.at(fx, fy)
    }

    /// Screen point to canvas-image coordinates.
    pub fn local(&self, p: (i32, i32)) -> (f32, f32) {
        ((p.0 - self.canvas.x) as f32, (p.1 - self.canvas.y) as f32)
    }

    pub fn snap(&self, d: &mut Driver) -> Result<RgbImage> {
        d.move_to(self.park)?;
        d.wait(RENDER_WAIT_MS)?;
        let c = self.canvas;
        capture::capture_rect(c.x, c.y, c.w as u32, c.h as u32)
    }

    /// Runs `paint`, returning the canvas before and after.
    pub fn before_after(&self, d: &mut Driver, paint: impl FnOnce(&mut Driver) -> Result<()>) -> Result<(RgbImage, RgbImage)> {
        let before = self.snap(d)?;
        paint(d)?;
        Ok((before, self.snap(d)?))
    }

    /// Runs `paint`, then returns what changed on the canvas and the after image.
    pub fn changes(&self, d: &mut Driver, paint: impl FnOnce(&mut Driver) -> Result<()>) -> Result<(Mask, RgbImage)> {
        let before = self.snap(d)?;
        paint(d)?;
        let after = self.snap(d)?;
        Ok((measure::diff(&before, &after, DIFF_THRESHOLD), after))
    }
}

/// A press-and-release at one point with generous waits.
pub fn dab(d: &mut Driver, p: (i32, i32), wait_ms: f32, wiggle: bool) -> Result<()> {
    d.move_to(p)?;
    d.wait(wait_ms)?;
    d.press()?;
    d.wait(wait_ms)?;
    if wiggle {
        d.move_to((p.0 + 1, p.1))?;
        d.wait(wait_ms)?;
        d.move_to(p)?;
        d.wait(wait_ms)?;
    }
    d.release();
    d.wait(wait_ms)
}

/// A held-down drag through `pts`, waiting `vertex_ms` after each move.
pub fn drag(d: &mut Driver, pts: &[(i32, i32)], edge_ms: f32, vertex_ms: f32) -> Result<()> {
    d.move_to(pts[0])?;
    d.wait(edge_ms)?;
    d.press()?;
    d.wait(edge_ms)?;
    for &p in &pts[1..] {
        d.move_to(p)?;
        d.wait(vertex_ms)?;
    }
    d.wait(edge_ms)?;
    d.release();
    d.wait(edge_ms)
}
