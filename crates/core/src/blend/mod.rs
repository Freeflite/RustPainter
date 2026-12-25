// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! Blend mode: flat colours for the shapes, minus the fine strokes that don't show,
//! plus translucent glaze strokes (soft brush at partial opacity) that build in-between
//! shades and gradients. Everything is judged by how the painting looks from a step
//! back (`seen`): a speckled area whose overall tone is right looks right.
//!
//! (Brushes: hard and medium rows at low opacity for glazes, the faint soft brush for the
//! lightest touches, splatters and rough for texture; see `crate::brushes`.)
//!
//! 1. The usual planner paints the palette flat. (Optionally, `merge_colors` first
//!    merges the palette down to fewer colours for glazes to shade: `base`, `recover`.)
//! 2. `prune`: small base strokes that lower the step-back error by less than their
//!    paint time is worth are left out, cheapest to lose first.
//! 3. `stages`: glazes go in after the base layer that settles their pixels, before the
//!    layers in front: spill onto pixels a later layer covers is free, so the sea can be
//!    glazed with long rows before the house in front of it is painted.
//! 4. `glaze`: at each stage, `search` values glazes (palette colour x strength x brush
//!    type and size) by the error they would remove with rows of long strokes over the
//!    runs that gain (`rows`, `shape`), minus the price of their paint time and UI
//!    changes (`cost`). The best is painted stroke by stroke on the simulated canvas
//!    (`canvas`, with the simulator's dab model), keeping only strokes that pay for
//!    themselves; then the next is picked on the new canvas, so later glazes refine
//!    earlier ones.
//! 5. `texture`: where the source is busier than the painting (`busy`: foliage,
//!    gravel, fur trimmed for time), splatter and rough clicks put flecks of the missing
//!    colours back, each kept only if it pays for its time.
//!
//! One exchange rate between time and error, `min_gain_per_min` (the user's trim
//! setting), prices both what pruning saves and what glazes cost.

mod base;
mod busy;
mod canvas;
mod cost;
mod glaze;
mod prune;
mod recover;
mod rows;
mod scene;
mod search;
mod shape;
mod stacks;
mod stages;
mod texture;
#[cfg(test)]
mod tests;

use crate::color::oklab;
use crate::estimate::estimate;
use crate::planner::{self, BrushKind, Plan, PlanInput, UNPAINTED};
use crate::profile::{BrushCfg, TimingCfg};
use crate::sim::{self, DabModel, Px};
use canvas::{rgb, Canvas};
use cost::Price;
use image::RgbImage;
use serde::{Deserialize, Serialize};

/// Glazes go after a base layer once it settles at least 1/STAGE_MIN_PIXELS of the
/// canvas (and after the last layer).
const STAGE_MIN_PIXELS: usize = 50;

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(default)]
pub struct BlendCfg {
    /// Paint with flat colours plus translucent glaze layers.
    pub enabled: bool,
    /// Merge the palette down to fewer flat colours that glazes then shade (faster, but
    /// loses hues glazes can't rebuild); off keeps every colour and lets pruning save
    /// the time.
    pub merge_colors: bool,
    /// When merging: flat colours to keep from the palette (0 = merge while a merge costs less error
    /// per second saved than `min_gain_per_min`, keeping at least a quarter).
    pub base_colors: usize,
    /// A colour more than 0.05 (Oklab) from its new base colour is only merged away if it
    /// covers a broad area and some palette colour glazed over the new colour comes
    /// this close to it.
    pub max_shade: f32,
    /// Glaze strengths to try: the mean alpha a block of glaze rows leaves.
    pub alphas: Vec<f32>,
    /// Glaze with the hard round brush (crisp rows that tile)...
    pub hard: bool,
    /// ...the medium one (soft-edged rows that blend into each other)...
    pub medium: bool,
    /// ...and/or the soft one (a faint haze, at most about 0.09 per row).
    pub soft: bool,
    /// Smallest glaze brush radius (canvas cells).
    pub min_radius: f32,
    /// Most glaze passes (each adds or extends one glaze step).
    pub max_glazes: usize,
    /// The price of paint time: every glaze stroke must lower the mean step-back error
    /// (`seen`) by at least this much per minute it takes, and so must every small base
    /// stroke that stays (see `prune`).
    pub min_gain_per_min: f32,
    /// Leave out small base strokes that don't pay for their time.
    pub prune: bool,
    /// Paint-time model for the trade-offs (None = like profiles/calibrated.toml).
    pub timing: Option<TimingCfg>,
    /// Texture pass: how much an area looking as busy as the source counts next to its
    /// colour (0 = no texture pass, 1 = alike).
    pub texture: f32,
}

impl Default for BlendCfg {
    fn default() -> Self {
        Self {
            enabled: false,
            merge_colors: false,
            base_colors: 0,
            max_shade: 0.04,
            alphas: vec![0.12, 0.25, 0.45],
            // The soft brush is faint (see `crate::brushes`): it can't reach most glaze
            // strengths, so hard and medium rows do most of the glazing.
            hard: true,
            medium: true,
            soft: true,
            min_radius: 1.0,
            max_glazes: 60,
            min_gain_per_min: TRIM_UNIT * DEFAULT_TRIM,
            prune: true,
            timing: None,
            texture: DEFAULT_TEXTURE,
        }
    }
}

/// One step of the trim setting, in `min_gain_per_min`.
pub const TRIM_UNIT: f32 = 0.0003;
pub const DEFAULT_TRIM: f32 = 5.0;
/// The texture weight the window and command line start from.
pub const DEFAULT_TEXTURE: f32 = 1.0;

impl BlendCfg {
    /// The user's trim setting: 0 paints every speck (and glazes at the price of trim 1),
    /// higher leaves out more fine detail that barely shows from a step back.
    pub fn set_trim(&mut self, trim: f32) {
        self.prune = trim > 0.0;
        self.min_gain_per_min = TRIM_UNIT * trim.max(1.0);
    }
}

/// Like `planner::plan`, plus glazes when `cfg.enabled`: a flat base in fewer colours,
/// then translucent glaze steps in palette colours. `source` is the image fitted to the
/// canvas (the one `inp.target` was quantized from); `brush` gives the radii and the
/// dab model the glazes are simulated with. Steps only use `inp.palette` colours.
pub fn plan_with_blend(inp: &PlanInput, source: &RgbImage, brush: &BrushCfg, cfg: &BlendCfg) -> Plan {
    if !cfg.enabled {
        return planner::plan(inp);
    }
    blend(inp, source, brush, cfg).0
}

/// The blend plan and the simulated canvas it was planned on.
fn blend(inp: &PlanInput, source: &RgbImage, brush: &BrushCfg, cfg: &BlendCfg) -> (Plan, Canvas) {
    let flat = planner::plan(inp);
    let (w, h, ncol) = (inp.width, inp.height, inp.palette.len());
    let timing = cfg.timing.clone().unwrap_or_else(cost::default_timing);
    let per_second = cfg.min_gain_per_min / 60.0 * (w * h) as f32;
    let mut plan = if cfg.merge_colors {
        let base_target = base_target(inp, &flat, &timing, cfg, per_second);
        planner::plan(&PlanInput { target: &base_target, ..*inp })
    } else {
        flat
    };
    if cfg.prune {
        prune::prune(&mut plan, &scene::Scene::new(inp, source), &timing, per_second);
    }
    let dabs = DabModel::from(brush);
    let stages = stages::stages(&plan, &dabs, w * h / STAGE_MIN_PIXELS);
    let px = sim::render(&plan, inp.palette, &start_canvas(inp), &dabs, |_, _, _| {});
    let shapes = shapes(brush, cfg, &dabs);
    let mut g = glaze::Glazer {
        cv: Canvas::new(w, h, px, source),
        palette: inp.palette,
        colors: (0..ncol).map(|c| (c, oklab(inp.palette[c]))).collect(),
        alphas: cfg.alphas.clone(),
        shapes,
        dabs,
        price: Price { timing, per_second },
    };
    plan.steps = g.interleave(&plan.steps, &stages, cfg.max_glazes);
    if cfg.texture > 0.0 {
        let prev = plan.steps.last().map(cost::Look::from);
        let mut t = texture::Texturer::new(&mut g.cv, inp.target, inp.palette, &brush.radii, dabs, &g.price, cfg.texture);
        let steps = t.add(prev);
        plan.steps.extend(steps);
    }
    (plan, g.cv)
}

/// The target merged down to the base colours (see `base`). `per_second`: the error a
/// second of paint time must buy.
fn base_target(inp: &PlanInput, flat: &Plan, timing: &TimingCfg, cfg: &BlendCfg, per_second: f32) -> Vec<u16> {
    let ncol = inp.palette.len();
    let mut secs = vec![0.0; ncol];
    for l in estimate(flat, timing).1 {
        secs[l.color] += l.seconds;
    }
    let mut counts = vec![0usize; ncol];
    for (&t, &s) in inp.target.iter().zip(inp.start) {
        counts[t as usize] += usize::from(t != s);
    }
    let coherence = recover::coherence(inp.target, inp.width, inp.height, ncol);
    let max_alpha = cfg.alphas.iter().copied().fold(0.0, f32::max);
    let shades = recover::shade_table(inp.palette, max_alpha);
    let colors = base::Colors { pixels: inp.width * inp.height, palette: inp.palette, counts: &counts, secs: &secs, coherence: &coherence, shades: &shades };
    let lim = base::Limits { keep: cfg.base_colors, min_keep: ncol.div_ceil(4).max(2), per_second: per_second as f64, max_shade: cfg.max_shade };
    let map = base::merge(&colors, &lim);
    inp.target.iter().map(|&t| map[t as usize] as u16).collect()
}

/// The canvas before painting: start colours, and the renderer's checkerboard where
/// nothing is painted yet.
fn start_canvas(inp: &PlanInput) -> Vec<Px> {
    let blank = sim::base_canvas(inp.width, inp.height, None);
    inp.start.iter().zip(blank).map(|(&s, b)| if s == UNPAINTED { b } else { rgb(inp.palette[s as usize]) }).collect()
}

/// Glaze brushes: every profile radius from `min_radius` up, for each brush allowed.
fn shapes(brush: &BrushCfg, cfg: &BlendCfg, dabs: &DabModel) -> Vec<shape::Shape> {
    let kinds = [(cfg.hard, BrushKind::Hard), (cfg.medium, BrushKind::Medium), (cfg.soft, BrushKind::Soft)];
    let mut radii: Vec<f32> = brush.radii.iter().copied().filter(|&r| r >= cfg.min_radius).collect();
    radii.sort_by(f32::total_cmp);
    radii.dedup();
    kinds.iter().filter(|k| k.0).flat_map(|&(_, k)| radii.iter().map(move |&r| shape::Shape::new(k, r, dabs))).collect()
}

