// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! The paint-UI profile: what the in-game sign editor offers and how fast it is.

mod brush;
mod settings;

pub use brush::BrushCfg;
pub use settings::{PlannerCfg, UiCfg};

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Profile {
    pub name: String,
    pub canvas: CanvasCfg,
    pub colors: ColorsCfg,
    pub brush: BrushCfg,
    pub timing: TimingCfg,
    #[serde(default)]
    pub planner: PlannerCfg,
    #[serde(default)]
    pub ui: UiCfg,
    #[serde(default)]
    pub glow: crate::glow::GlowCfg,
    #[serde(default)]
    pub blend: crate::blend::BlendCfg,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct CanvasCfg {
    pub width: u32,
    pub height: u32,
    /// Color of a fresh canvas, if known.
    #[serde(default)]
    pub blank: Option<String>,
    /// Screen pixels per canvas pixel (the smallest paintable dot), set by calibration.
    /// When set, the canvas size follows the current setup box instead of width/height.
    #[serde(default)]
    pub cell_px: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ColorMode {
    /// Any color can be entered; the planner chooses the palette.
    Free,
    /// Only the listed palette colors can be picked.
    Fixed,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ColorsCfg {
    pub mode: ColorMode,
    pub max_colors: usize,
    #[serde(default)]
    pub palette: Vec<String>,
}

/// The waits the painter uses. The game connects successive mouse positions with brush
/// dabs, so a stroke costs a few waits per corner, not per pixel.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct TimingCfg {
    /// Wait after moving to a stroke's start, in milliseconds.
    pub travel_ms: f32,
    /// Wait after pressing the button, in milliseconds.
    pub down_ms: f32,
    /// Wait after releasing the button, in milliseconds.
    pub up_ms: f32,
    /// Wait after each move while the button is held, in milliseconds.
    pub vertex_ms: f32,
    /// Longest straight segment the game draws in one move (0 = no limit).
    #[serde(default)]
    pub max_segment_px: f32,
    /// Seconds to change color (hex field).
    pub color_switch: f32,
    /// Seconds to change brush size (size field).
    pub brush_switch: f32,
    /// Seconds to change brush type (one click).
    #[serde(default = "kind_switch")]
    pub kind_switch: f32,
    /// Seconds to change opacity (opacity field).
    #[serde(default = "opacity_switch")]
    pub opacity_switch: f32,
}

/// Measured by deep calibration (median of every brush-type change).
fn kind_switch() -> f32 {
    0.15
}

/// Measured by deep calibration (median of every opacity change).
fn opacity_switch() -> f32 {
    0.65
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_profile_parses() {
        let p: Profile = toml::from_str(include_str!("../../../../profiles/rust-default.toml")).unwrap();
        assert_eq!(p.timing.travel_ms, 50.0);
        assert_eq!(p.timing.max_segment_px, 64.0);
        assert_eq!(p.brush.radius_for_size(3.0), 3.0);
        assert_eq!(p.ui.key_delay_ms, 15.0);
    }
}
