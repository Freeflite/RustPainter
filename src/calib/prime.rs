// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! Paints the whole canvas black before any test, so every test mark lands on the same
//! clean, high-contrast background: no wood grain, leftover paint or HDR surprises.

use super::measure::average;
use super::probe;
use super::session::Session;
use anyhow::Result;
use rustpainter_core::color::to_hex;

pub const BACKGROUND: [u8; 3] = [0, 0, 0];
/// Test marks alternate between these: both stand out on black, and from each other.
pub const MARKS: [[u8; 3]; 2] = [[255, 255, 255], [255, 255, 0]];

/// Big enough to cover the canvas in a few dozen rows on any sign (sizes aren't measured yet).
const SIZE: f32 = 64.0;
const ROW_PX: i32 = 24;
/// Generous waits: input timing isn't measured yet either.
const WAIT_MS: f32 = 60.0;

pub fn run(s: &mut Session) -> Result<()> {
    s.color(BACKGROUND)?;
    s.size(SIZE)?;
    let c = s.probe.canvas;
    let (left, right, bottom) = (c.x, c.x + c.w - 1, c.y + c.h - 1);
    let mut pts = Vec::new();
    let mut y = c.y;
    let mut forward = true;
    loop {
        let row = y.min(bottom);
        let (a, b) = if forward { (left, right) } else { (right, left) };
        pts.extend([(a, row), (b, row)]);
        if row == bottom {
            break;
        }
        forward = !forward;
        y += ROW_PX;
    }
    probe::drag(s.d, &pts, WAIT_MS, WAIT_MS)?;
    let shown = average(&s.probe.snap(s.d)?);
    s.say(format!("Painted the canvas black for clean test marks (it now reads {} on screen)", to_hex(shown)));
    s.test_colors = MARKS;
    Ok(())
}
