// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! The saved setup: where the canvas and the controls are on screen.

use super::rect::ScreenRect;
use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

pub const SETUP_FILE: &str = "setup.json";
/// Screenshot taken during setup (used to notice when the view has changed).
pub const SCREEN_FILE: &str = "screen.png";
/// Screenshot with the boxes and click targets drawn on it, for checking by eye.
pub const CHECK_FILE: &str = "check.png";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Setup {
    pub screen_w: u32,
    pub screen_h: u32,
    /// The paintable canvas area.
    pub canvas: ScreenRect,
    /// The control panel, from the TOOLS header down to the bottom of the colour picker.
    pub controls: ScreenRect,
    /// Screen pixels per texture pixel of this sign: measured at setup, or learnt from a
    /// painted canvas (see `paint::texels`). Unknown: plans use the calibrated size.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub texel_px: Option<f32>,
    /// Screen px of brush radius per SIZE on this sign, measured at setup.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size_scale: Option<f32>,
    /// A neon sign: its panel and brushes (`canvas` is its mesh, `controls` its panel).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub neon: Option<crate::neon::sign::NeonSetup>,
}

impl Setup {
    pub fn load(dir: &Path) -> Result<Setup> {
        let path = dir.join(SETUP_FILE);
        let text = fs::read_to_string(&path)
            .with_context(|| format!("no setup found at {}; run `rustpainter setup` first", path.display()))?;
        serde_json::from_str(&text).with_context(|| format!("reading {}", path.display()))
    }

    pub fn save(&self, dir: &Path) -> Result<()> {
        fs::create_dir_all(dir)?;
        fs::write(dir.join(SETUP_FILE), serde_json::to_string_pretty(self)?)?;
        Ok(())
    }

    /// Whether anything is known about how big brush marks come out on this sign. Without
    /// it plans use the square canvas's sizes, which leave gaps on some signs.
    pub fn is_measured(&self) -> bool {
        self.neon.is_some() || self.texel_px.is_some() || self.size_scale.is_some()
    }

    /// Fails if the screen resolution changed since setup.
    pub fn check_screen(&self) -> Result<()> {
        let (w, h) = rustpainter_winio::capture::screen_size();
        if (w, h) != (self.screen_w, self.screen_h) {
            bail!(
                "the screen is {w}x{h} but setup was done at {}x{}; run `rustpainter setup` again",
                self.screen_w,
                self.screen_h
            );
        }
        Ok(())
    }
}
