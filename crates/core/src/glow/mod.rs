// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! Neon glow mode: dim halo colours are painted as soft, low-opacity glows around the
//! bright lines instead of flat patches.
//!
//! 1. `classify`: background (largest colour), dim glow colours, bright line colours.
//! 2. `remap`: glow pixels become background for the usual hard-brush plan, except thin
//!    dim lines (dim outlines, glitch streaks), which stay crisp.
//! 3. `halo` + `fit`: measure each line colour's halo in the source (alpha vs distance)
//!    and fit soft passes to it (shared radii, wide to narrow, opacity per colour) with
//!    the simulator's dab model; `paths` gives the lines' centre lines to paint them on.
//! 4. `aura`: a few soft rows give the faint haze over the whole shape.
//! 5. `refine`: tune every soft step's opacity on the rendered image, where glows overlap.
//!
//! The soft steps go right after the background's steps.

pub mod aura;
pub mod classify;
pub mod fit;
pub mod halo;
pub mod paths;
pub mod refine;
pub mod remap;
pub mod skeleton;
#[cfg(test)]
mod tests;

pub use classify::{classify, Classes};

use crate::planner::{self, BrushKind, Plan, PlanInput, Step};
use crate::profile::BrushCfg;
use crate::sim::DabModel;
use image::RgbImage;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(default)]
pub struct GlowCfg {
    /// Paint dim halo colours as soft glows instead of flat patches.
    pub enabled: bool,
    /// Palette colours within this much Oklab L of the background count as glow colours.
    pub dim_lightness: f32,
    /// Most opacity a soft glow pass may use (the fit picks the values below it).
    pub opacity: f32,
    /// Most soft passes, each narrower than the last.
    pub passes: usize,
    /// Scales the measured halo strength (1 = match the source).
    pub strength: f32,
    /// Line pieces shorter than this many pixels get no glow (specks, glitch dots).
    pub min_len: f32,
    /// Thin pieces (dim outlines, glitch streaks) of glow colours at least this far (Oklab
    /// L) from the background stay crisp lines...
    pub keep_lightness: f32,
    /// ...if they have at least this many pixels.
    pub keep_min_px: usize,
}

impl Default for GlowCfg {
    fn default() -> Self {
        Self {
            enabled: false,
            dim_lightness: 0.4,
            opacity: 0.3,
            passes: 3,
            strength: 1.0,
            min_len: 2.0,
            keep_lightness: 0.2,
            keep_min_px: 4,
        }
    }
}

/// The brush glows are painted with: medium, a smooth blob at nearly full strength. (The
/// soft brush leaves at most about 0.09 per stroke, too faint for most halos.)
pub const HALO_BRUSH: BrushKind = BrushKind::Medium;

/// The opacity the in-game field gets: two decimals (the painter types `{:.2}`), at
/// least 0.01.
pub fn typed_opacity(o: f32) -> f32 {
    (o * 100.0).round().max(1.0) / 100.0
}

/// Like `planner::plan`, plus soft glow steps after the background when `cfg.enabled`.
/// `source` is the image fitted to the canvas (the one `inp.target` was quantized from).
pub fn plan_with_glow(inp: &PlanInput, source: &RgbImage, brush: &BrushCfg, cfg: &GlowCfg) -> Plan {
    if !cfg.enabled {
        return planner::plan(inp);
    }
    let k = classify(inp.palette, inp.target, cfg.dim_lightness);
    let target = remap::remap(inp.target, inp.width, inp.height, inp.palette, &k, cfg.keep_lightness, cfg.keep_min_px);
    let mut plan = planner::plan(&PlanInput { target: &target, ..*inp });
    let steps = glow_steps(inp, &target, source, brush, cfg, &k);
    // After the background's steps (none if the canvas already has that colour).
    let at = plan.steps.iter().take_while(|s| s.color == k.background).count();
    plan.steps.splice(at..at, steps);
    plan
}

/// The soft steps: the aura, then the line glows widest pass first (one step per line
/// colour). `remapped` is the target the hard-brush planner gets.
pub fn glow_steps(inp: &PlanInput, remapped: &[u16], source: &RgbImage, brush: &BrushCfg, cfg: &GlowCfg, k: &Classes) -> Vec<Step> {
    let (w, h) = (inp.width, inp.height);
    let r_min = brush.radii.iter().copied().filter(|&r| r > 0.0).fold(f32::MAX, f32::min);
    let r_max = brush.radii.iter().copied().fold(0.0, f32::max);
    if k.lines.is_empty() || r_max <= 0.0 {
        return Vec::new();
    }
    let reach = r_max.ceil() as usize + 1;
    let halos = halo::measure(source, inp.target, inp.palette, k.background, &k.lines, reach);
    let lines: Vec<paths::LinePaths> = k.lines.iter().map(|&c| paths::line_paths(inp.target, w, h, c)).collect();
    let wants: Vec<fit::Want> = halos
        .iter()
        .zip(&lines)
        .map(|(hl, lp)| fit::Want {
            x: (0..=reach).map(|d| d as f32 + (lp.width - 1.0).max(0.0) / 2.0).collect(),
            alpha: hl.alpha.iter().map(|&a| (a - hl.floor).max(0.0) * cfg.strength).collect(),
            weight: hl.weight.clone(),
        })
        .collect();
    let dabs = DabModel::from(brush);
    let passes = fit::fit(&wants, (r_min, r_max), cfg.passes, cfg.opacity, &dabs);
    // The aura colour is already dim, so it may go up to full opacity.
    let mut steps: Vec<Step> = aura::aura_step(inp.target, w, h, k, r_max, 0.5).into_iter().collect();
    let mut caps = vec![1.0; steps.len()];
    for (p, pass) in passes.iter().enumerate() {
        // Every other pass in reverse colour order, so one colour carries over.
        let mut order: Vec<(&paths::LinePaths, &f32)> = lines.iter().zip(&pass.opacity).collect();
        if p % 2 == 1 {
            order.reverse();
        }
        for (lp, &opacity) in order {
            let strokes = paths::pass_strokes(&lp.paths, pass.radius, cfg.min_len);
            if opacity > 0.0 && !strokes.is_empty() {
                steps.push(Step { color: lp.color, radius: pass.radius, opacity, brush: HALO_BRUSH, strokes });
                caps.push(cfg.opacity);
            }
        }
    }
    for s in &mut steps {
        s.opacity = typed_opacity(s.opacity);
    }
    let goal = refine::Goal { target: remapped, background: k.background, palette: inp.palette, source, strength: cfg.strength };
    refine::refine(&mut steps, &caps, &goal, &dabs);
    steps
}
