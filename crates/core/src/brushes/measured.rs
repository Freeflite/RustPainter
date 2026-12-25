// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! What each brush leaves, read from the deep-calibration sheets of 12/19/2026 (HDR off;
//! the HDR-on capture agreed wherever HDR didn't clip). Shapes are from single clicks at
//! radius 16-34 px, where a pixel of edge blur no longer matters; strengths from the
//! opacity sheets.
//!
//! What held for every brush: opacity is linear (hard: 0.15 -> 0.144, 0.35 -> 0.346,
//! 0.60 -> 0.598); separate strokes stack like `1 - (1 - a)^n`; going over the same
//! spot within one drag adds nothing; colours mix on the typed sRGB values (7.8 steps
//! off, against 38-45 for linear light).

use super::{BrushKind, Model, Texture};

/// Where a mark's centre lands from the clicked point, in screen pixels (x right, y
/// down), at the sign's camera-reset view: both captures agree to half a pixel.
pub const MARK_OFFSET_PX: [f32; 2] = [-2.5, 1.6];

const LINEAR: &[(f32, f32)] = &[(1.0, 1.0)];

/// The size mapping is fitted on this one.
const HARD: Model = Model { reach: 1.0, falloff: 0.0, strength: LINEAR, texture: None };
/// Drags come out 1.19-1.20 times as wide as a round one, and a click covers 1.84 times
/// the round disc: half-width 1.2 radii.
const SQUARE: Model = Model { reach: 1.2, falloff: 0.0, strength: LINEAR, texture: None };
/// About 0.09 of the colour per stroke at full opacity, at any size or spacing (half of
/// that at 0.6); fades out by half at half the radius, with a faint tail to 1.5.
const SOFT: Model = Model { reach: 1.5, falloff: 6.0, strength: &[(1.0, 0.09)], texture: None };
/// Peak 0.88-0.98, edge 1.25-1.36 radii, half at 0.55-0.62: a smooth blob.
const MEDIUM: Model = Model { reach: 1.3, falloff: 3.0, strength: &[(0.2, 0.17), (0.45, 0.40), (1.0, 0.92)], texture: None };
/// Edge 0.72-0.87 radii, nearly solid in the middle, mottled and ragged further out; the
/// same stamp every click (clicks differ by 0.04-0.08).
const ROUGH: Model = Model { reach: 0.75, falloff: 0.5, strength: LINEAR, texture: Some(Texture { density: 0.95, random: false }) };
/// Flecks out to 1.0-1.06 radii, 0.84-0.92 of the centre painted; random every click.
const SPLATTER_A: Model = Model { reach: 1.05, falloff: 1.2, strength: LINEAR, texture: Some(Texture { density: 0.9, random: true }) };
/// A solid core to about half the radius, flecks out to 1.15; random every click.
const SPLATTER_B: Model = Model { reach: 1.15, falloff: 2.0, strength: LINEAR, texture: Some(Texture { density: 1.1, random: true }) };

pub fn model(kind: BrushKind) -> &'static Model {
    match kind {
        BrushKind::Hard => &HARD,
        BrushKind::Soft => &SOFT,
        BrushKind::Square => &SQUARE,
        BrushKind::Medium => &MEDIUM,
        BrushKind::Rough => &ROUGH,
        BrushKind::SplatterA => &SPLATTER_A,
        BrushKind::SplatterB => &SPLATTER_B,
    }
}
