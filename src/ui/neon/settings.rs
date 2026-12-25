// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! What the user picked for neon signs, saved to rustpainter-neon.json between runs.

use crate::neon::frames::{NeonSource, TextSpec};
use rustpainter_core::anim::Preset;
use rustpainter_core::neon::{NeonCfg, NeonStyle};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

const FILE: &str = "rustpainter-neon.json";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct NeonSettings {
    pub source: NeonSource,
    /// Pictures for "a picture per frame", in order.
    pub pictures: Vec<PathBuf>,
    pub text: TextSpec,
    /// How one picture or the text moves on an animated sign.
    pub preset: Preset,
    pub style: NeonStyle,
    pub colors: usize,
    /// Bright, saturated neon colours rather than the picture's own.
    pub boost: bool,
}

impl Default for NeonSettings {
    fn default() -> Self {
        let cfg = NeonCfg::default();
        NeonSettings {
            source: NeonSource::Picture,
            pictures: Vec::new(),
            text: TextSpec::default(),
            preset: Preset::Still,
            style: cfg.style,
            colors: cfg.max_colors,
            boost: cfg.boost,
        }
    }
}

impl NeonSettings {
    pub fn load() -> NeonSettings {
        fs::read_to_string(FILE).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
    }

    pub fn save(&self) {
        if let Ok(t) = serde_json::to_string_pretty(self) {
            let _ = fs::write(FILE, t);
        }
    }

    pub fn cfg(&self) -> NeonCfg {
        NeonCfg { style: self.style, max_colors: self.colors.max(1), boost: self.boost }
    }
}
