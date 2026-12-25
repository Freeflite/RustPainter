// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! The whole plan, step by step: which cells light up, one palette for all frames (with
//! anti-aliasing colours folded away), the style, cleanup, each frame's target and fresh
//! strokes, then copy-or-fresh for each later frame.

use super::colors::{boost, finish, quantize_lit, Indexed};
use super::frames::{plan_frames, Ctx};
use super::lit::{lit_cells, LitFrame, DARK_L};
use super::sim::{replay, to_index};
use super::{blends, clean, filled, outline, style};
use super::{NeonBrushes, NeonCfg, NeonFrame, NeonPlan, NeonStep, NeonStyle};
use crate::color::{oklab, Lab};
use crate::profile::TimingCfg;
use image::imageops::{self, FilterType};
use image::RgbaImage;

/// What planning the frames starts from.
pub(super) struct Prepared {
    pub w: usize,
    pub h: usize,
    pub style: NeonStyle,
    pub palette: Vec<[u8; 3]>,
    /// Each frame's target: palette index per cell, `palette.len()` = off.
    pub targets: Vec<Vec<u16>>,
    /// Each frame's steps on a blank frame.
    pub fresh: Vec<Vec<NeonStep>>,
}

pub(super) fn plan_all(pics: &[RgbaImage], brushes: &NeonBrushes, cfg: &NeonCfg, t: &TimingCfg) -> NeonPlan {
    let p = prepare(pics, brushes, cfg);
    let cx = Ctx { w: p.w, h: p.h, palette: &p.palette, brushes, t };
    let frames = if p.w == 0 || p.h == 0 {
        pics.iter().map(|_| NeonFrame { copy_previous: false, steps: Vec::new(), result: Vec::new(), missed: 0 }).collect()
    } else {
        plan_frames(&cx, &p.targets, p.fresh)
    };
    NeonPlan { width: p.w, height: p.h, style: p.style, frames }
}

pub(super) fn prepare(pics: &[RgbaImage], brushes: &NeonBrushes, cfg: &NeonCfg) -> Prepared {
    let (w, h) = pics.first().map_or((0, 0), |p| (p.width() as usize, p.height() as usize));
    let lits: Vec<LitFrame> = pics
        .iter()
        .map(|p| {
            if p.dimensions() == (w as u32, h as u32) {
                lit_cells(p)
            } else {
                lit_cells(&imageops::resize(p, w as u32, h as u32, FilterType::Triangle))
            }
        })
        .collect();
    let mut q = quantize_lit(&lits, cfg);
    blends::fold_blends(&mut q, w, h, &fade_ends(&lits, cfg.boost));
    let flat = style::flatness(&lits, &q, w, h);
    finish(&mut q, cfg.boost);
    let clear = lits.iter().map(|l| l.clear).sum::<f32>() / lits.len().max(1) as f32;
    let style = match style::choose(cfg.style, flat, clear) {
        NeonStyle::Auto => NeonStyle::Filled,
        s => s,
    };
    let r0 = brushes.radii.iter().copied().filter(|&r| r > 0.0).fold(f32::MAX, f32::min);
    let cc = clean::CleanCfg::new(if r0 == f32::MAX { 1.0 } else { r0 }, style);
    let off = q.palette.len() as u16;
    for f in &mut q.frames {
        clean::clean(f, w, h, off, &cc);
    }
    let Indexed { palette, frames: cleaned } = q;
    let blank = vec![off; w * h];
    let fresh: Vec<Vec<NeonStep>> = cleaned
        .iter()
        .map(|f| match style {
            NeonStyle::Outline => outline::outline_steps(f, w, h, &palette, &brushes.radii),
            _ => filled::plan_steps(f, &blank, w, h, &palette, brushes),
        })
        .collect();
    // An outline's target is what its strokes cover.
    let targets = match style {
        NeonStyle::Outline => fresh.iter().map(|s| to_index(&replay(&vec![None; w * h], w, h, s, &brushes.radii), &palette)).collect(),
        _ => cleaned,
    };
    Prepared { w, h, style, palette, targets, fresh }
}

/// Colours shapes may fade into at their edges: black, and each frame's background
/// colour (boosted like the cells when it shows).
fn fade_ends(lits: &[LitFrame], boosted: bool) -> Vec<Lab> {
    let mut ends = vec![oklab([0, 0, 0])];
    for bg in lits.iter().filter_map(|l| l.background) {
        let shows = oklab(bg)[0] >= DARK_L;
        ends.push(oklab(if boosted && shows { boost(bg) } else { bg }));
    }
    ends
}

/// The shared palette for `pics` (fitted to the grid) and the style Auto would pick, the
/// way `prepare` finds them.
pub(super) fn palette_and_style(pics: &[RgbaImage], cfg: &NeonCfg) -> (Vec<[u8; 3]>, NeonStyle) {
    let (w, h) = pics.first().map_or((0, 0), |p| (p.width() as usize, p.height() as usize));
    let lits: Vec<LitFrame> = pics.iter().map(lit_cells).collect();
    let mut q = quantize_lit(&lits, cfg);
    blends::fold_blends(&mut q, w, h, &fade_ends(&lits, cfg.boost));
    let flat = style::flatness(&lits, &q, w, h);
    finish(&mut q, cfg.boost);
    let clear = lits.iter().map(|l| l.clear).sum::<f32>() / lits.len().max(1) as f32;
    let style = match style::choose(cfg.style, flat, clear) {
        NeonStyle::Auto => NeonStyle::Filled,
        s => s,
    };
    (q.palette, style)
}
