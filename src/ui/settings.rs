// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! What the user picked in the window, saved to rustpainter-ui.json between runs, and
//! how it turns into planner options.

use super::quality::{self, DEFAULT_QUALITY};
use crate::cli::{BrushArg, FitArg, PlanOpts};
use crate::game::guard;
use rustpainter_core::tone::Tone;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

const FILE: &str = "rustpainter-ui.json";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Style {
    /// Whichever of the others suits the image best (see `crate::auto`).
    Auto,
    Flat,
    Blend,
    Glow,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub image: Option<PathBuf>,
    pub style: Style,
    pub colors: usize,
    pub detail: f32,
    /// Blur in source pixels; 0 = off.
    pub smooth: f32,
    pub square_brush: bool,
    pub pixel_art: bool,
    /// Merge colour specks smaller than this many grid cells.
    pub min_area: usize,
    /// Part of the image to paint, as fractions of its width and height: x, y, w, h.
    pub crop: Option<[f32; 4]>,
    /// Stretch the picture (or the crop box, then free of the sign's shape) to fill the
    /// sign, instead of fitting all of it in with bands of its border colour.
    pub stretch: bool,
    /// Blend style: how hard to trim fine detail that barely shows (0 = none).
    pub trim: f32,
    /// Blend style: how much texture flecks count (0 = none).
    pub texture: f32,
    /// Colour, grey, or one phosphor colour.
    pub tone: Tone,
    /// One Faster / Better slider instead of the separate ones.
    pub simple: bool,
    /// Simple mode's slider: 0 fastest, 1 best-looking.
    pub quality: f32,
    /// While a run drives the game: lock the input, show the status panel. Not part of
    /// the plan.
    pub guard: guard::Options,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            image: None,
            style: Style::Auto,
            colors: 48,
            detail: 0.5,
            smooth: 0.0,
            square_brush: false,
            pixel_art: false,
            min_area: 2,
            crop: None,
            stretch: false,
            trim: rustpainter_core::blend::DEFAULT_TRIM,
            texture: rustpainter_core::blend::DEFAULT_TEXTURE,
            tone: Tone::Color,
            simple: true,
            quality: DEFAULT_QUALITY,
            guard: guard::Options::default(),
        }
    }
}

impl Settings {
    pub fn load() -> Settings {
        fs::read_to_string(FILE).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
    }

    pub fn save(&self) {
        if let Ok(t) = serde_json::to_string_pretty(self) {
            let _ = fs::write(FILE, t);
        }
    }

    /// The settings that make the plan: these, with what isn't part of it left out, so
    /// changing that doesn't plan again.
    pub fn plan_key(&self) -> Settings {
        Settings { guard: guard::Options::default(), ..self.clone() }
    }

    /// Copies what the quality slider stands for into the separate sliders (when
    /// switching to advanced, so the plan stays the same).
    pub fn spell_out(&mut self) {
        let d = quality::derive(self.quality);
        (self.detail, self.colors, self.min_area, self.trim, self.texture) = (d.detail, d.colors, d.min_area, d.trim, d.texture);
        self.smooth = 0.0;
    }

    /// The settings that plan: the separate sliders, or in simple mode the quality
    /// slider's.
    fn effective(&self) -> Settings {
        let mut s = self.clone();
        if s.simple {
            s.spell_out();
        }
        s
    }

    /// Planner options for an image of `img_w` x `img_h` pixels.
    pub fn plan_opts(&self, img_w: u32, img_h: u32) -> PlanOpts {
        let s = self.effective();
        let crop = s.crop.map(|[x, y, w, h]| {
            let px = |f: f32, n: u32| (f * n as f32).round().max(0.0) as u32;
            (px(x, img_w), px(y, img_h), px(w, img_w).max(1), px(h, img_h).max(1))
        });
        PlanOpts {
            profile: None,
            colors: Some(s.colors),
            canvas: None,
            crop,
            min_area: Some(s.min_area),
            fit: if s.stretch { FitArg::Stretch } else { FitArg::Contain },
            detail: s.detail,
            pixel_art: s.pixel_art,
            smooth: (s.smooth > 0.0).then_some(s.smooth),
            brush: Some(if s.square_brush { BrushArg::Square } else { BrushArg::Round }),
            tone: (s.tone != Tone::Color).then(|| s.tone.into()),
            auto: s.style == Style::Auto,
            blend: s.style == Style::Blend,
            trim: matches!(s.style, Style::Blend | Style::Auto).then_some(s.trim),
            texture: matches!(s.style, Style::Blend | Style::Auto).then_some(s.texture),
            glow: s.style == Style::Glow,
            denoise: false,
            blank: None,
            spill: 0.0,
        }
    }
}
