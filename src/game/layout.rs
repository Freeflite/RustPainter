// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! Where each sign-editor control sits inside the controls box (TOOLS header down to the
//! bottom of the colour picker), as fractions of that box. Measured from a screenshot at
//! in-game UI scale 1.0; the setup review screen shows these points so they can be checked.

use super::rect::ScreenRect;

// Every on-screen control is listed (the variant order indexes the position tables),
// even ones the painter doesn't use yet.
#[allow(dead_code)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tool {
    Brush,
    Eraser,
    Eyedropper,
}

#[allow(dead_code)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BrushType {
    Soft,
    Medium,
    Hard,
    Square,
    Rough,
    SplatterA,
    SplatterB,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Field {
    Size,
    Spacing,
    Opacity,
    Hex,
}

const TOOLS_Y: f32 = 0.120;
const TOOL_X: [f32; 3] = [0.377, 0.493, 0.607];
const BRUSH_Y: f32 = 0.310;
const BRUSH_X: [f32; 7] = [0.143, 0.259, 0.377, 0.491, 0.607, 0.726, 0.844];
/// Numeric boxes at the right end of the SIZE / SPACING / OPACITY sliders.
const FIELD_X: f32 = 0.890;
const FIELD_Y: [f32; 3] = [0.383, 0.442, 0.501];
/// The hex text box under the colour preview.
const HEX: (f32, f32) = (0.846, 0.944);
/// Inner part of the current-colour preview swatch (x0, y0, x1, y1).
const PREVIEW: (f32, f32, f32, f32) = (0.79, 0.69, 0.90, 0.86);

#[derive(Debug, Clone, Copy)]
pub struct Layout {
    pub controls: ScreenRect,
}

impl Layout {
    pub fn tool(&self, t: Tool) -> (i32, i32) {
        self.controls.at(TOOL_X[t as usize], TOOLS_Y)
    }

    pub fn brush(&self, b: BrushType) -> (i32, i32) {
        self.controls.at(BRUSH_X[b as usize], BRUSH_Y)
    }

    pub fn field(&self, f: Field) -> (i32, i32) {
        match f {
            Field::Hex => self.controls.at(HEX.0, HEX.1),
            _ => self.controls.at(FIELD_X, FIELD_Y[f as usize]),
        }
    }

    pub fn preview(&self) -> ScreenRect {
        self.controls.sub(PREVIEW.0, PREVIEW.1, PREVIEW.2, PREVIEW.3)
    }

    /// Every click target with a short label, for the setup review screen. The brush
    /// buttons sit close together, so their labels are short enough not to run into
    /// the next one.
    pub fn markers(&self) -> Vec<((i32, i32), &'static str)> {
        let p = self.preview();
        vec![
            (self.tool(Tool::Brush), "brush tool"),
            (self.brush(BrushType::Soft), "soft"),
            (self.brush(BrushType::Medium), "med"),
            (self.brush(BrushType::Hard), "hard"),
            (self.brush(BrushType::Square), "sq"),
            (self.brush(BrushType::Rough), "rough"),
            (self.brush(BrushType::SplatterA), "spl A"),
            (self.brush(BrushType::SplatterB), "spl B"),
            (self.field(Field::Size), "size"),
            (self.field(Field::Spacing), "spacing"),
            (self.field(Field::Opacity), "opacity"),
            ((p.x + p.w / 2, p.y + p.h / 2), "colour preview"),
            (self.field(Field::Hex), "hex"),
        ]
    }
}
