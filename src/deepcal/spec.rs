// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! What a deep-calibration test is: one mark (or a few on the same spot) in one cell of
//! a sheet, with the settings typed for it. Everything is in screen pixels from the
//! canvas's top-left corner, exactly as painted, so the analysis can find each mark.

use crate::game::layout::BrushType;
use rustpainter_core::brushes::BrushKind;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Brush {
    Soft,
    Medium,
    Hard,
    Square,
    Rough,
    SplatterA,
    SplatterB,
}

pub const ALL_BRUSHES: [Brush; 7] = [Brush::Soft, Brush::Medium, Brush::Hard, Brush::Square, Brush::Rough, Brush::SplatterA, Brush::SplatterB];

impl Brush {
    /// The planner's name for it.
    pub fn kind(self) -> BrushKind {
        match self {
            Brush::Soft => BrushKind::Soft,
            Brush::Medium => BrushKind::Medium,
            Brush::Hard => BrushKind::Hard,
            Brush::Square => BrushKind::Square,
            Brush::Rough => BrushKind::Rough,
            Brush::SplatterA => BrushKind::SplatterA,
            Brush::SplatterB => BrushKind::SplatterB,
        }
    }

    pub fn game(self) -> BrushType {
        match self {
            Brush::Soft => BrushType::Soft,
            Brush::Medium => BrushType::Medium,
            Brush::Hard => BrushType::Hard,
            Brush::Square => BrushType::Square,
            Brush::Rough => BrushType::Rough,
            Brush::SplatterA => BrushType::SplatterA,
            Brush::SplatterB => BrushType::SplatterB,
        }
    }
}

/// How the mark is made.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Shape {
    /// `passes` clicks on the same spot.
    Spot { passes: u32 },
    /// `passes` separate drags along the same straight line.
    Line { passes: u32 },
    /// One drag back and forth along the line, covering it `passes` times.
    Zigzag { passes: u32 },
}

impl Shape {
    #[cfg(test)]
    pub fn passes(self) -> u32 {
        match self {
            Shape::Spot { passes } | Shape::Line { passes } | Shape::Zigzag { passes } => passes,
        }
    }
}

/// The settings typed into the sign editor, as typed (two decimals).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Settings {
    pub brush: Brush,
    pub size: f32,
    pub opacity: f32,
    pub spacing: f32,
    pub color: [u8; 3],
}

impl Settings {
    pub fn new(brush: Brush, size: f32, opacity: f32, spacing: f32, color: [u8; 3]) -> Self {
        let typed = |v: f32| (v * 100.0).round() / 100.0;
        Self { brush, size: typed(size), opacity: typed(opacity), spacing: typed(spacing), color }
    }

    /// Order that keeps UI changes few: brush, spacing, size, opacity, then colour.
    pub fn order_key(&self) -> (Brush, u32, u32, u32, [u8; 3]) {
        let k = |v: f32| (v * 100.0).round() as u32;
        (self.brush, k(self.spacing), k(self.size), k(self.opacity), self.color)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Test {
    pub id: usize,
    pub family: String,
    /// The cell: x, y, width, height.
    pub cell: [i32; 4],
    /// Colour painted over the whole cell first (None: the sheet's ground shows).
    pub under: Option<[u8; 3]>,
    pub set: Settings,
    pub shape: Shape,
    /// Brush radius the profile's size mapping expects for `set.size`.
    pub radius_px: f32,
    /// The drags, in order (a single point is a click).
    pub strokes: Vec<Vec<[i32; 2]>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Sheet {
    pub name: String,
    pub about: String,
    /// The colour the whole canvas is painted first.
    pub ground: [u8; 3],
    pub tests: Vec<Test>,
}

impl Sheet {
    pub fn strokes(&self) -> usize {
        self.tests.iter().map(|t| t.strokes.len() + usize::from(t.under.is_some())).sum()
    }
}
