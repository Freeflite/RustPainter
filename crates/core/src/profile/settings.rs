// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! Planner tuning and how the painter drives the sign editor UI.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(default)]
pub struct PlannerCfg {
    pub row_overlap: f32,
    pub raster_min_radius: f32,
    pub raster_min_run: f32,
    pub min_gain_per_px: f32,
    pub min_stroke_gain: f32,
    pub min_region_area: usize,
    /// Traced strokes are straightened where this keeps them within this many pixels.
    pub simplify_tolerance: f32,
    /// With spill enabled, most finished pixels one link between strokes may repaint.
    pub link_max_damage: usize,
}

impl Default for PlannerCfg {
    fn default() -> Self {
        Self {
            row_overlap: 0.15,
            raster_min_radius: 2.0,
            raster_min_run: 3.0,
            min_gain_per_px: 0.5,
            min_stroke_gain: 0.2,
            min_region_area: 4,
            simplify_tolerance: 0.6,
            link_max_damage: 4,
        }
    }
}

/// How the painter drives the sign editor UI.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(default)]
pub struct UiCfg {
    /// Text typed before the hex digits in the colour field.
    pub hex_prefix: String,
    /// Wait between key presses, in milliseconds.
    pub key_delay_ms: f32,
    /// Wait after clicking a control, in milliseconds.
    pub click_settle_ms: f32,
    /// Wait after confirming a field with Enter, in milliseconds.
    pub field_settle_ms: f32,
    /// The game only paints a single dab after the mouse moves while pressed, so dabs
    /// get a 1-pixel wiggle.
    pub dab_wiggle: bool,
    /// Screenshots show the colour preview brighter than the real colour (Windows HDR):
    /// a channel value v reads as about 255 * (v/255)^gamma. Used only to judge the swatch.
    pub preview_gamma: f32,
}

impl Default for UiCfg {
    fn default() -> Self {
        Self {
            hex_prefix: String::new(),
            key_delay_ms: 15.0,
            click_settle_ms: 60.0,
            field_settle_ms: 100.0,
            dab_wiggle: false,
            preview_gamma: 0.68,
        }
    }
}
