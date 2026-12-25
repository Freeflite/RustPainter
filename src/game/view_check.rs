// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! Compares the screen now with the setup screenshot, to catch a changed view or a
//! different kind of sign (whose frame sits somewhere else) before painting.

use crate::out::say;
use super::rect::ScreenRect;
use super::setup_file::{Setup, SCREEN_FILE};
use crate::calib::measure::similarity;
use anyhow::{bail, Context, Result};
use image::RgbImage;
use rustpainter_winio::capture;
use std::path::Path;

const STRIP: i32 = 24;
/// Below this the view is a bit different: warn.
const MIN_LIKENESS: f32 = 0.85;
/// Below this the sign's frame is clearly somewhere else (zoom, another sign): stop.
const MIN_FRAME_TO_GO: f32 = 0.70;

/// Strips just outside the canvas box: the sign's frame, which painting doesn't change.
fn frame_strips(c: ScreenRect) -> [ScreenRect; 4] {
    [
        ScreenRect { x: c.x, y: c.y - STRIP, w: c.w, h: STRIP },
        ScreenRect { x: c.x, y: c.y + c.h, w: c.w, h: STRIP },
        ScreenRect { x: c.x - STRIP, y: c.y, w: STRIP, h: c.h },
        ScreenRect { x: c.x + c.w, y: c.y, w: STRIP, h: c.h },
    ]
}

fn frame_likeness(then: &RgbImage, now: &RgbImage, canvas: ScreenRect) -> f32 {
    let strips = frame_strips(canvas);
    strips.iter().map(|s| similarity(&s.crop(then), &s.crop(now))).sum::<f32>() / strips.len() as f32
}

/// Stops if the sign's frame is clearly not where it was during setup (different zoom or
/// sign); warns if it or the control panel look somewhat different.
pub fn warn_if_changed(dir: &Path, setup: &Setup) -> Result<()> {
    let then = image::open(dir.join(SCREEN_FILE)).context("reading the setup screenshot")?.to_rgb8();
    let now = capture::capture_screen()?;
    let frame = frame_likeness(&then, &now, setup.canvas);
    if frame < MIN_FRAME_TO_GO {
        bail!(
            "the sign's frame isn't where it was during setup ({:.0}% alike), so strokes would land in the \
             wrong place. Use the same view as setup (camera button, then the same zoom-out if you \
             zoomed out for a banner) or run `rustpainter setup \
             --auto{}` for this view",
            frame * 100.0,
            if dir == Path::new("setup") { String::new() } else { format!(" --dir {}", dir.display()) }
        );
    }
    if frame < MIN_LIKENESS {
        say!(
            "Warning: the sign's frame doesn't match setup ({:.0}% alike). If this is a different kind of sign, \
             press F9 now to stop and run `rustpainter setup` on it.",
            frame * 100.0
        );
    }
    let controls = similarity(&setup.controls.crop(&then), &setup.controls.crop(&now));
    if controls < MIN_LIKENESS {
        say!("Warning: the controls look different from setup ({:.0}% alike). If things go wrong, run setup again.", controls * 100.0);
    }
    Ok(())
}
