// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! The sign being painted: its setup (where the canvas and controls are on screen, and
//! what setup measured about it) and this PC's calibrated profile. Setting up at another
//! sign replaces it, so there's nothing about a sign to pick by hand.

use crate::game::setup_file::{Setup, SETUP_FILE};
use crate::pipeline::CALIBRATED_PROFILE;
use std::path::PathBuf;

/// Folder holding the sign's setup.json.
pub const SETUP_DIR: &str = "setup";

#[derive(Debug, Clone, PartialEq)]
pub struct Sign {
    pub setup: PathBuf,
    /// Calibrated profile (written by calibration, once per PC).
    pub profile: PathBuf,
}

impl Sign {
    pub fn current() -> Sign {
        Sign { setup: SETUP_DIR.into(), profile: CALIBRATED_PROFILE.into() }
    }

    pub fn setup(&self) -> Option<Setup> {
        Setup::load(&self.setup).ok()
    }

    pub fn is_set_up(&self) -> bool {
        self.setup.join(SETUP_FILE).exists()
    }

    pub fn is_calibrated(&self) -> bool {
        self.profile.exists()
    }

    /// Canvas width / height on screen, if set up.
    pub fn aspect(&self) -> Option<f32> {
        self.setup().map(|s| s.canvas.w as f32 / s.canvas.h.max(1) as f32)
    }

    /// What's known about the sign, in a line.
    pub fn describe(&self) -> Option<String> {
        let s = self.setup()?;
        if let Some(n) = &s.neon {
            return Some(n.describe());
        }
        Some(match s.texel_px {
            Some(t) => format!("{:.0} x {:.0} texture pixels, {t:.2} screen px each", s.canvas.w as f32 / t, s.canvas.h as f32 / t),
            None if s.is_measured() => format!("Canvas {} x {} px on screen, measured", s.canvas.w, s.canvas.h),
            None => format!(
                "Canvas {} x {} px on screen, not measured: marks may come out the wrong size and leave gaps. Set it up \
                 again and press F9 when it asks to measure.",
                s.canvas.w, s.canvas.h
            ),
        })
    }
}
