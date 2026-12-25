// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! Brush settings: sizes, the SIZE-field mapping, spacing and whether a stroke builds up.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct BrushCfg {
    /// Available brush radii in canvas pixels.
    pub radii: Vec<f32>,
    #[serde(default = "one")]
    pub opacity: f32,
    /// In-game Spacing value to use while painting (fraction of the brush radius
    /// between dabs). Used by the painter, not the planner.
    #[serde(default = "quarter")]
    pub spacing: f32,
    /// Brush radius in SCREEN pixels = SIZE field value * `size_scale` + `size_offset`
    /// (the painter scales plan radii from canvas to screen pixels first).
    #[serde(default = "one")]
    pub size_scale: f32,
    #[serde(default)]
    pub size_offset: f32,
    /// Smallest SIZE value that paints (calibration measures it).
    #[serde(default)]
    pub min_size: f32,
    /// Overlapping dabs within one stroke build opacity up (like a spray), instead of
    /// the stroke capping at the brush opacity. (What each brush's dab leaves is built
    /// in: see `crate::brushes`.)
    #[serde(default = "yes")]
    pub opacity_builds_up: bool,
}

impl BrushCfg {
    /// Brush radius in screen pixels for a value of the in-game SIZE field.
    pub fn radius_for_size(&self, size: f32) -> f32 {
        size * self.size_scale + self.size_offset
    }

    /// SIZE field value that gives screen radius `r` (inverse of `radius_for_size`),
    /// never below `min_size` or 0.01.
    pub fn size_for_radius(&self, r: f32) -> f32 {
        ((r - self.size_offset) / self.size_scale).max(self.min_size).max(0.01)
    }
}

fn one() -> f32 {
    1.0
}

fn quarter() -> f32 {
    0.25
}

fn yes() -> bool {
    true
}

#[cfg(test)]
mod tests {
    use super::BrushCfg;

    #[test]
    fn size_radius_roundtrip() {
        let mut b = BrushCfg {
            radii: vec![],
            opacity: 1.0,
            spacing: 0.25,
            size_scale: 0.5,
            size_offset: 1.0,
            min_size: 0.0,
            opacity_builds_up: true,
        };
        assert_eq!(b.radius_for_size(8.0), 5.0);
        assert!((b.size_for_radius(5.0) - 8.0).abs() < 1e-6);
        assert_eq!(b.size_for_radius(0.0), 0.01);
        b.min_size = 1.0;
        assert_eq!(b.size_for_radius(0.0), 1.0);
    }
}
