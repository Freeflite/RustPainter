// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! Cleanup of one frame's target before planning:
//! 1. colour specks (too small to paint in their own colour) take the colour around them;
//! 2. small enclosed off holes are filled, since the glow of the paint around them would
//!    swallow them anyway;
//! 3. lit bits no smallest-brush dab fits inside (a dab would spill onto off cells) are
//!    dropped when they're under about half a dab. Bigger ones, such as thin lines, stay
//!    and get painted a brush wide.

use super::morph::opened;
use super::regions::{majority_around, regions, touches_edge};
use super::NeonStyle;
use std::f32::consts::PI;

pub(super) struct CleanCfg {
    /// Smallest brush radius, in cells.
    r0: f32,
    /// Same-colour groups under this many cells are specks.
    speck: usize,
    /// Enclosed off holes up to this many cells are filled.
    hole: usize,
    /// Unpaintable lit bits under this many cells are dropped.
    bit: usize,
}

impl CleanCfg {
    /// Sizes in smallest-dab areas. Outlines of busy pictures get bigger specks merged.
    pub(super) fn new(r0: f32, style: NeonStyle) -> Self {
        let dab = PI * r0 * r0;
        let outline = style == NeonStyle::Outline;
        let cells = |k: f32| (k * dab).round() as usize;
        CleanCfg { r0, speck: cells(if outline { 1.5 } else { 0.5 }), hole: cells(1.0), bit: cells(0.5) }
    }
}

/// Cleans `idx` (palette index per cell, `off` where off) in place.
pub(super) fn clean(idx: &mut [u16], w: usize, h: usize, off: u16, c: &CleanCfg) {
    if w == 0 || h == 0 {
        return;
    }
    let lit_key = |v: u16| (v != off).then_some(v as u32);
    for g in regions(w, h, true, |i| lit_key(idx[i])) {
        if g.len() < c.speck {
            if let Some(v) = majority_around(&g, idx, w, h, |v| v != off) {
                g.iter().for_each(|&i| idx[i] = v);
            }
        }
    }
    for g in regions(w, h, false, |i| (idx[i] == off).then_some(0)) {
        if g.len() <= c.hole && !touches_edge(&g, w, h) {
            if let Some(v) = majority_around(&g, idx, w, h, |v| v != off) {
                g.iter().for_each(|&i| idx[i] = v);
            }
        }
    }
    let lit: Vec<bool> = idx.iter().map(|&v| v != off).collect();
    let reach = opened(&lit, w, h, c.r0);
    for g in regions(w, h, true, |i| (lit[i] && !reach[i]).then_some(0)) {
        if g.len() < c.bit {
            g.iter().for_each(|&i| idx[i] = off);
        }
    }
}
