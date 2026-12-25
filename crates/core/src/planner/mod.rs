// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! Turns a color-indexed target image into brush strokes.
//!
//! Strategy: back to front, big brush to small.
//! * Colors are painted largest area first, so the background (majority color) goes
//!   down first with the biggest brush. A color may spill onto any pixel that a *later*
//!   color will paint over, so early layers can be fast and sloppy; only the last
//!   color on each pixel has to be precise.
//! * Within a color, brushes go from largest to smallest. Each brush first fills wide
//!   areas with long back-and-forth rows, then a "walker" follows edges, curves and
//!   thin lines with continuous strokes. Anything a brush can't reach without
//!   spilling onto finished work is left for the next smaller brush.

mod layer;
mod order;
mod rows;
mod walker;

pub use crate::brushes::BrushKind;
use crate::color::{dist2 as lab_dist2, oklab, to_hex, Lab, Rgb};
use crate::edt::dist_sq;
pub use crate::geom::Tip;
use crate::geom::{self, Pt};
use crate::profile::PlannerCfg;
use layer::Layer;
use order::order_strokes;
use serde::Serialize;

/// Canvas state for a pixel no color has been painted on yet.
pub const UNPAINTED: u16 = u16::MAX;

/// One UI setting (color + brush type + size + opacity) and the strokes painted with it.
#[derive(Debug, Clone, Serialize)]
pub struct Step {
    pub color: usize,
    pub radius: f32,
    pub opacity: f32,
    pub brush: BrushKind,
    /// Each stroke is a polyline of brush-center positions in canvas pixels.
    /// A single point is a dab.
    pub strokes: Vec<Vec<Pt>>,
}

impl Step {
    /// Covers what it paints completely (a solid layer, not a glaze): full opacity with
    /// a brush that is solid to its edge. The soft brush at full opacity is still a glaze.
    pub fn solid(&self) -> bool {
        let m = self.brush.model();
        self.opacity >= 1.0 && m.flat() && m.strength(1.0) >= 1.0
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct Plan {
    pub width: usize,
    pub height: usize,
    pub palette: Vec<String>,
    /// Palette indices in the order they are painted.
    pub order: Vec<usize>,
    pub steps: Vec<Step>,
    pub unpainted_pixels: usize,
}

pub struct PlanInput<'a> {
    pub width: usize,
    pub height: usize,
    pub target: &'a [u16],
    pub palette: &'a [Rgb],
    /// Canvas state before painting (UNPAINTED or a palette index per pixel).
    pub start: &'a [u16],
    pub radii: &'a [f32],
    pub opacity: f32,
    /// A layer may paint over already-finished pixels whose color is within this
    /// Oklab distance of its own (0 = never). Trades invisible error for speed.
    pub spill: f32,
    pub cfg: &'a PlannerCfg,
    /// Brush tip for the flat layers (square = crisp pixel-art squares).
    pub tip: Tip,
}

pub fn plan(inp: &PlanInput) -> Plan {
    let (w, h) = (inp.width, inp.height);
    let n = w * h;
    let ncol = inp.palette.len();
    let labs: Vec<Lab> = inp.palette.iter().map(|&c| oklab(c)).collect();
    let mut cur = inp.start.to_vec();

    let mut need = vec![0usize; ncol];
    for i in 0..n {
        if cur[i] != inp.target[i] {
            need[inp.target[i] as usize] += 1;
        }
    }
    let mut order: Vec<usize> = (0..ncol).filter(|&c| need[c] > 0).collect();
    order.sort_by(|&a, &b| need[b].cmp(&need[a]));
    let mut rank = vec![usize::MAX; ncol];
    for (k, &c) in order.iter().enumerate() {
        rank[c] = k;
    }

    let mut radii: Vec<f32> = inp.radii.iter().copied().filter(|r| *r > 0.0).collect();
    radii.sort_by(|a, b| b.total_cmp(a));
    radii.dedup();

    let mut steps: Vec<Step> = Vec::new();
    let mut unpainted = 0;
    let mut pen: Pt = [w as f32 / 2.0, h as f32 / 2.0];
    let brush = if inp.tip == Tip::Square { BrushKind::Square } else { BrushKind::Hard };

    for (k, &c) in order.iter().enumerate() {
        // Pixels this layer may touch: its own, plus anything a later layer repaints.
        let allowed: Vec<bool> = inp
            .target
            .iter()
            .map(|&t| {
                let rk = rank[t as usize];
                rk != usize::MAX && rk >= k
            })
            .collect();
        // Finished pixels of a near-identical color, which links between strokes may
        // cross when spill is enabled.
        let near_color: Vec<bool> =
            (0..ncol).map(|t| inp.spill > 0.0 && lab_dist2(labs[t], labs[c]) <= inp.spill * inp.spill).collect();
        let near: Vec<bool> = (0..n).map(|i| !allowed[i] && near_color[inp.target[i] as usize]).collect();
        let remaining: Vec<bool> = (0..n).map(|i| inp.target[i] as usize == c && cur[i] as usize != c).collect();
        let left = remaining.iter().filter(|&&b| b).count();
        let blocked: Vec<bool> = allowed.iter().map(|&a| !a).collect();
        let dsq_out = dist_sq(&blocked, w, h, inp.tip);

        let mut layer = Layer { w, h, allowed: &allowed, near: &near, remaining, left, cfg: inp.cfg, relaxed: false, tip: inp.tip };
        let first_step = steps.len();
        for (ri, &r) in radii.iter().enumerate() {
            if layer.left == 0 {
                break;
            }
            let strokes = layer.pass(r, ri + 1 == radii.len(), &dsq_out);
            if !strokes.is_empty() {
                let strokes = layer.link(order_strokes(strokes, &mut pen, |a, b| layer.links(a, b, r)), r);
                steps.push(Step { color: c, radius: r, opacity: inp.opacity, brush, strokes });
            }
        }
        if layer.left > 0 {
            if let Some(&r) = radii.last() {
                let strokes = layer.thin_pass(r);
                if !strokes.is_empty() {
                    let strokes = order_strokes(strokes, &mut pen, |_, _| false);
                    // Same brush as the layer's last step: add to it rather than switch.
                    let has_own_step = steps.len() > first_step;
                    match steps.last_mut() {
                        Some(s) if has_own_step && s.radius == r => s.strokes.extend(strokes),
                        _ => steps.push(Step { color: c, radius: r, opacity: inp.opacity, brush, strokes }),
                    }
                }
            }
        }
        unpainted += layer.left;
        for s in &steps[first_step..] {
            for st in &s.strokes {
                geom::stroke_tip(w, h, st, s.radius, inp.tip, |i| cur[i] = c as u16);
            }
        }
    }

    let palette = inp.palette.iter().map(|&c| to_hex(c)).collect();
    Plan { width: w, height: h, palette, order, steps, unpainted_pixels: unpainted }
}
