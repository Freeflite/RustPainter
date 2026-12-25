// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! The texture pass: splatter and rough clicks where the source is busier than the
//! planned painting, usually fine detail trimmed for time (foliage, gravel, fur, bark).
//!
//! Where a colour went missing (the target wants it, the canvas shows something else)
//! and the area looks calmer than the source (`busy`), clicks of that colour with a
//! textured brush put flecks back. Every click is painted on the simulated canvas and
//! kept only if the step-back error plus `weight` times the texture error drops by more
//! than its time is worth. One setting (brush, size, colour) is one step; a step stays
//! only if its clicks also pay for the UI changes.

use super::busy::Busy;
use super::canvas::{rgb, Canvas};
use super::cost::{Look, Price};
use crate::brushes::{BrushKind, TEXTURED};
use crate::color::{oklab, Lab, Rgb};
use crate::geom::Pt;
use crate::planner::Step;
use crate::seen::{self, dist};
use crate::sim::{DabModel, Px, StrokeMask};
use std::collections::HashMap;

/// A pixel is missing colour c when the target wants c and the canvas shows something
/// at least this far from it (Oklab).
const MISSING: f32 = 0.08;
/// A click goes where at least this share of its square is missing its colour.
const MIN_SHARE: f32 = 0.12;
/// Settings tried per round (best potential first), and texture steps at most.
const TRY: usize = 8;
const MAX_STEPS: usize = 40;
/// Clicks each brush is first tried on, to pick the brush for a setting.
const SAMPLE: usize = 10;
/// Click radii (canvas cells): flecks smaller than a cell can't show, and the game's
/// flecks grow with the brush.
const RADII: (f32, f32) = (2.0, 9.0);
/// A click may cost at most this share of the (weighted) texture it adds in step-back
/// error: flecks restore busyness, they don't get to smear the colours.
const MAX_COLOUR_LOSS: f32 = 0.5;

type Rect = (usize, usize, usize, usize);

/// One kept click: the canvas pixels it changed (for undo) and where.
struct Kept {
    undo: Vec<(usize, Px)>,
    rect: Rect,
}

pub struct Texturer<'a> {
    pub cv: &'a mut Canvas,
    pub busy: Busy,
    pub target: &'a [u16],
    pub palette: &'a [Rgb],
    labs: Vec<Lab>,
    radii: Vec<f32>,
    dabs: DabModel,
    price: &'a Price,
    weight: f32,
    mask: StrokeMask,
}

impl<'a> Texturer<'a> {
    pub fn new(cv: &'a mut Canvas, target: &'a [u16], palette: &'a [Rgb], radii: &[f32], dabs: DabModel, price: &'a Price, weight: f32) -> Self {
        let busy = Busy::new(cv, (3.0 * seen::SIGMA).ceil() as usize);
        let mask = StrokeMask::new(cv.w, cv.h);
        let mut radii: Vec<f32> = radii.iter().copied().filter(|r| (RADII.0..=RADII.1).contains(r)).collect();
        radii.sort_by(f32::total_cmp);
        radii.dedup();
        Self { cv, busy, target, palette, labs: palette.iter().map(|&c| oklab(c)).collect(), radii, dabs, price, weight, mask }
    }

    /// Texture steps to go after `prev`.
    pub fn add(&mut self, mut prev: Option<Look>) -> Vec<Step> {
        let mut steps = Vec::new();
        let mut failed: Vec<(usize, u32)> = Vec::new();
        while steps.len() < MAX_STEPS {
            let mut painted = false;
            let tries: Vec<_> = self.settings().into_iter().filter(|(k, _)| !failed.contains(&(k.0, k.1.to_bits()))).take(TRY).collect();
            for ((color, r), sites) in tries {
                let key = (color, r.to_bits());
                let Some(brush) = self.best_brush(color, r, &sites) else {
                    failed.push(key);
                    continue;
                };
                match self.sweep(Step { color, radius: r, opacity: 1.0, brush, strokes: Vec::new() }, &sites, prev) {
                    Some(step) => {
                        prev = Some(Look::from(&step));
                        steps.push(step);
                        painted = true;
                        break;
                    }
                    None => failed.push(key),
                }
            }
            if !painted {
                break;
            }
        }
        steps
    }

    /// Click sites per (colour, radius), best potential first: on a grid one radius apart,
    /// where the source is busier and enough of the square is missing that colour.
    fn settings(&self) -> Vec<((usize, f32), Vec<Pt>)> {
        let (w, h) = (self.cv.w, self.cv.h);
        let mut by: HashMap<(usize, u32), (f32, Vec<Pt>)> = HashMap::new();
        let mut counts = vec![0u32; self.palette.len()];
        for &r in &self.radii {
            let (half, gap) = (r.ceil() as usize, r.max(1.5));
            let rows = (h as f32 / gap).ceil() as usize;
            for row in 0..rows {
                let y = ((row as f32 + 0.5) * gap) as usize;
                if y >= h {
                    continue;
                }
                let shift = if row % 2 == 1 { gap / 2.0 } else { 0.0 };
                let cols = ((w as f32 - shift) / gap).ceil() as usize;
                let mut line: Vec<usize> = (0..cols).map(|k| ((k as f32 + 0.5) * gap + shift) as usize).filter(|&x| x < w).collect();
                if row % 2 == 1 {
                    line.reverse();
                }
                for x in line {
                    let deficit = self.busy.deficit(y * w + x);
                    if deficit <= 0.0 {
                        continue;
                    }
                    counts.iter_mut().for_each(|c| *c = 0);
                    let (x0, y0, x1, y1) = (x.saturating_sub(half), y.saturating_sub(half), (x + half + 1).min(w), (y + half + 1).min(h));
                    for i in (y0..y1).flat_map(|yy| (x0..x1).map(move |xx| yy * w + xx)) {
                        let t = self.target[i] as usize;
                        if dist(self.cv.lab[i], self.labs[t]) > MISSING {
                            counts[t] += 1;
                        }
                    }
                    let Some((c, &n)) = counts.iter().enumerate().max_by_key(|&(_, &n)| n) else { continue };
                    let share = n as f32 / ((x1 - x0) * (y1 - y0)) as f32;
                    if share >= MIN_SHARE {
                        let e = by.entry((c, r.to_bits())).or_default();
                        e.0 += share * deficit;
                        e.1.push([x as f32, y as f32]);
                    }
                }
            }
        }
        let mut out: Vec<(f32, (usize, f32), Vec<Pt>)> = by.into_iter().map(|((c, r), (p, sites))| (p, (c, f32::from_bits(r)), sites)).collect();
        out.sort_by(|a, b| b.0.total_cmp(&a.0));
        out.into_iter().map(|(_, k, s)| (k, s)).collect()
    }

    /// The textured brush whose clicks earn most on the first few sites, if any earns.
    fn best_brush(&mut self, color: usize, r: f32, sites: &[Pt]) -> Option<BrushKind> {
        let mut best: Option<(f32, BrushKind)> = None;
        for brush in TEXTURED {
            let step = Step { color, radius: r, opacity: 1.0, brush, strokes: Vec::new() };
            let mut sum = 0.0;
            for &p in sites.iter().take(SAMPLE) {
                let (v, kept) = self.click(&step, p);
                self.revert(kept);
                sum += v.max(0.0);
            }
            if sum > 0.0 && best.is_none_or(|b| sum > b.0) {
                best = Some((sum, brush));
            }
        }
        best.map(|b| b.1)
    }

    /// Clicks `step` at every site that pays; the step if they also pay for its UI
    /// changes after `prev`, else None with the canvas as it was.
    fn sweep(&mut self, mut step: Step, sites: &[Pt], prev: Option<Look>) -> Option<Step> {
        let (mut kept, mut earned) = (Vec::new(), 0.0);
        for &p in sites {
            let (v, k) = self.click(&step, p);
            if v > 0.0 {
                step.strokes.push(vec![p]);
                kept.push(k);
                earned += v;
            } else {
                self.revert(k);
            }
        }
        let net = earned - self.price.per_second * self.price.insert(prev, Look::from(&step), None);
        if step.strokes.is_empty() || net <= 0.0 {
            kept.into_iter().rev().for_each(|k| self.revert(k));
            return None;
        }
        Some(step)
    }

    /// Paints one click of `step` at `p`: what it earns (error drop minus its time) and
    /// how to take it back.
    fn click(&mut self, step: &Step, p: Pt) -> (f32, Kept) {
        self.mask.paint(step, &[p], &self.dabs);
        let (w, h) = (self.cv.w, self.cv.h);
        let (mut x0, mut y0, mut x1, mut y1) = (w, h, 0, 0);
        for &i in &self.mask.touched {
            let (x, y) = (i % w, i / w);
            (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x + 1), y1.max(y + 1));
        }
        if x1 == 0 {
            self.mask.clear();
            return (0.0, Kept { undo: Vec::new(), rect: (0, 0, 0, 0) });
        }
        let rect = (x0, y0, x1, y1);
        let area = self.busy.around(rect);
        let score = |t: &Self| (t.cv.error_in(area), t.weight * t.busy.error(area));
        let before = score(self);
        let mut undo = Vec::new();
        self.cv.apply(&self.mask, rgb(self.palette[step.color]), &mut undo);
        self.mask.clear();
        self.busy.update(self.cv, rect);
        let after = score(self);
        let (colour, texture) = (before.0 - after.0, before.1 - after.1);
        let value = colour + texture - self.price.per_second * self.price.stroke(&[p]);
        let smears = colour < 0.0 && -colour > MAX_COLOUR_LOSS * texture.max(0.0);
        (if smears { value.min(0.0) } else { value }, Kept { undo, rect })
    }

    fn revert(&mut self, k: Kept) {
        if k.undo.is_empty() {
            return;
        }
        self.cv.undo(&k.undo);
        self.busy.update(self.cv, k.rect);
    }
}
