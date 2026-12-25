// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! Neon signs: plans pictures for the neon sign editor.
//!
//! The neon editor has no opacity, spacing or brush shapes: a brush and an eraser in 4
//! fixed round sizes, solid colours, and new paint replaces what's under it. Unpainted
//! cells are see-through ("off"), dark colours barely show, and lit paint glows a little
//! into dark gaps next to it. Animated signs have 3 or 5 frames; each frame starts blank
//! unless COPY PREVIOUS FRAME copies the one before into it.
//!
//! Plans work on a grid of cells where the game's brush is round (a sign whose texture
//! pixels are stretched on screen gets cells stretched the same way).
//!
//! How a plan is made (`pipeline`): `lit` decides which cells light up, `colors` gives all
//! frames one palette (`blends` drops anti-aliasing colours), `clean` tidies each frame,
//! `style` picks Filled or Outline, `filled` / `outline` make the strokes, and `frames`
//! picks copy-and-fix or fresh for each later frame. `sim` replays strokes, `estimate`
//! times them and `preview` draws a frame.

mod blends;
mod clean;
mod colors;
mod estimate;
mod filled;
mod fit;
mod frames;
mod lit;
mod morph;
mod order;
mod outline;
mod pipeline;
mod preview;
mod regions;
mod sim;
mod style;
mod thin_lines;
mod tube_chain;
mod tube_copy;
mod tube_frames;
mod tube_joins;
mod tubes;
#[cfg(test)]
mod tests;

pub use estimate::default_timing;

use crate::geom::Pt;
use crate::profile::TimingCfg;
use image::{RgbImage, RgbaImage};
use serde::{Deserialize, Serialize};

/// The neon editor's painting tools.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum NeonTool {
    Brush,
    Eraser,
}

/// How a picture becomes neon.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum NeonStyle {
    /// Filled for flat-colour pictures on a clear background, else Outline.
    #[default]
    Auto,
    /// Shapes filled solid (logos).
    Filled,
    /// Lines along edges and thin parts (photos become neon line drawings).
    Outline,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct NeonCfg {
    pub style: NeonStyle,
    /// Most lit colours (off doesn't count).
    pub max_colors: usize,
    /// Push colours to full brightness and strong saturation, the way neon looks.
    pub boost: bool,
}

impl Default for NeonCfg {
    fn default() -> Self {
        NeonCfg { style: NeonStyle::Auto, max_colors: 6, boost: true }
    }
}

/// The sign's 4 brush sizes as radii in grid cells, smallest first (the eraser has the
/// same sizes).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NeonBrushes {
    pub radii: [f32; 4],
}

/// One setting (tool, size, colour) and the strokes painted with it.
#[derive(Debug, Clone, PartialEq)]
pub struct NeonStep {
    pub tool: NeonTool,
    /// Which of the 4 sizes (0 = smallest).
    pub size: usize,
    /// Paint colour (ignored by the eraser).
    pub color: [u8; 3],
    /// Polylines of brush-centre positions in grid cells; a single point is a dab.
    pub strokes: Vec<Vec<Pt>>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct NeonFrame {
    /// Press COPY PREVIOUS FRAME first (the frame starts as a copy of the one before);
    /// otherwise it starts blank.
    pub copy_previous: bool,
    pub steps: Vec<NeonStep>,
    /// What the frame looks like once painted (simulated from the strokes): the lit
    /// colour of each cell, row by row, or None where it's off.
    pub result: Vec<Option<[u8; 3]>>,
    /// Cells the picture lights that even the smallest brush couldn't reach.
    pub missed: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct NeonPlan {
    pub width: usize,
    pub height: usize,
    /// The style used (never Auto).
    pub style: NeonStyle,
    pub frames: Vec<NeonFrame>,
}

/// Fits a picture to the sign: letterboxed to `aspect` (the sign's width / height on
/// screen), then resampled to the `w` x `h` grid (which may squash it, undoing stretched
/// cells). Transparent outside the picture.
pub fn fit(img: &RgbaImage, w: usize, h: usize, aspect: f32) -> RgbaImage {
    fit::fit(img, w, h, aspect)
}

/// Plans every frame. `frames` are pictures already fitted to the grid with `fit`; one
/// picture is a static sign (or one frame). Copy-or-fresh decisions use
/// `default_timing()`; `plan_with_timing` takes the profile's timing instead.
pub fn plan(frames: &[RgbaImage], brushes: &NeonBrushes, cfg: &NeonCfg) -> NeonPlan {
    plan_with_timing(frames, brushes, cfg, &default_timing())
}

/// Like `plan`, deciding copy-and-fix or fresh for each later frame with timing `t`.
pub fn plan_with_timing(frames: &[RgbaImage], brushes: &NeonBrushes, cfg: &NeonCfg, t: &TimingCfg) -> NeonPlan {
    pipeline::plan_all(frames, brushes, cfg, t)
}

/// Plans lettering and line art as tubes: every line traced on the frames at full size
/// and painted as one smooth drag (`frames` at the sign's shape, any size; bigger traces
/// finer), on a `w` x `h` grid. A frame that only adds tubes to the one before copies it.
pub fn plan_tubes(frames: &[RgbaImage], w: usize, h: usize, brushes: &NeonBrushes, cfg: &NeonCfg) -> NeonPlan {
    tube_frames::plan_tubes(frames, w, h, brushes, cfg)
}

/// The style Auto picks for `fitted` (pictures fitted to the grid with `fit`).
pub fn auto_style(fitted: &[RgbaImage], cfg: &NeonCfg) -> NeonStyle {
    pipeline::palette_and_style(fitted, &NeonCfg { style: NeonStyle::Auto, ..cfg.clone() }).1
}

/// Seconds to paint the plan: strokes, plus tool, size and colour changes and frame
/// switches.
pub fn estimate(plan: &NeonPlan, t: &TimingCfg) -> f64 {
    estimate::seconds(plan, t)
}

/// How frame `frame` looks lit: glowing colours over the dark editor background, `scale`
/// screen pixels per cell across and `scale * stretch` down.
pub fn preview(plan: &NeonPlan, frame: usize, stretch: f32, scale: u32) -> RgbImage {
    preview::render(plan, frame, stretch, scale)
}
