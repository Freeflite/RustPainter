// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! The Auto style. Filled suits flat-coloured pictures on a clear background (logos);
//! anything else (photos, gradients, busy art) becomes an Outline.
//!
//! Measured on the lit cells whose 8 neighbours all share their palette colour (so
//! anti-aliased edges don't count; all lit cells if there are too few of those):
//! * few colours: the 16 most common source colours, at 4 bits per channel, cover at
//!   least 75% of them;
//! * low quantisation error: their mean Oklab distance from the average source colour
//!   of their palette colour is at most 0.035;
//! * clear background: at least 10% of the picture's own box (around its opaque cells)
//!   is off, averaged over the frames.

use super::colors::Indexed;
use super::lit::LitFrame;
use super::regions::nbrs;
use super::NeonStyle;
use crate::color::{dist2, oklab, Lab};

const TOP_BINS: usize = 16;
const MIN_COVERAGE: f32 = 0.75;
const MAX_ERROR: f32 = 0.035;
const MIN_CLEAR: f32 = 0.1;

#[derive(Debug, Clone, Copy)]
pub(super) struct Flatness {
    /// Share of measured cells in the most common colour bins.
    pub coverage: f32,
    /// Mean Oklab distance of measured cells from their colour's average.
    pub error: f32,
}

pub(super) fn choose(style: NeonStyle, flat: Flatness, clear: f32) -> NeonStyle {
    match style {
        NeonStyle::Auto if flat.coverage >= MIN_COVERAGE && flat.error <= MAX_ERROR && clear >= MIN_CLEAR => NeonStyle::Filled,
        NeonStyle::Auto => NeonStyle::Outline,
        s => s,
    }
}

/// How flat the pictures are, given their lit cells and palette indices (before merging).
pub(super) fn flatness(lits: &[LitFrame], q: &Indexed, w: usize, h: usize) -> Flatness {
    let n = q.palette.len();
    let mut cells: Vec<(usize, Lab, [u8; 3])> = Vec::new();
    let mut all: Vec<(usize, Lab, [u8; 3])> = Vec::new();
    for (lit, idx) in lits.iter().zip(&q.frames) {
        for (i, c) in lit.cells.iter().enumerate() {
            let (Some(c), v) = (c, idx[i]) else { continue };
            if v as usize >= n {
                continue;
            }
            let item = (v as usize, oklab(*c), *c);
            if nbrs(i, w, h, true).all(|j| idx[j] == v) {
                cells.push(item);
            }
            all.push(item);
        }
    }
    if cells.len() < 50 || cells.len() * 20 < all.len() {
        cells = all;
    }
    if cells.is_empty() {
        return Flatness { coverage: 1.0, error: 0.0 };
    }
    let mut bins = vec![0u32; 4096];
    for (_, _, c) in &cells {
        bins[((c[0] as usize >> 4) << 8) | ((c[1] as usize >> 4) << 4) | (c[2] as usize >> 4)] += 1;
    }
    bins.sort_unstable_by(|a, b| b.cmp(a));
    let top: u32 = bins.iter().take(TOP_BINS).sum();
    let mut sum = vec![[0f32; 3]; n];
    let mut count = vec![0f32; n];
    for (v, l, _) in &cells {
        for k in 0..3 {
            sum[*v][k] += l[k];
        }
        count[*v] += 1.0;
    }
    let mean: Vec<Lab> = sum.iter().zip(&count).map(|(s, &c)| s.map(|v| v / c.max(1.0))).collect();
    let err: f32 = cells.iter().map(|(v, l, _)| dist2(*l, mean[*v]).sqrt()).sum();
    Flatness { coverage: top as f32 / cells.len() as f32, error: err / cells.len() as f32 }
}
