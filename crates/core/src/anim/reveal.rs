// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! Left-to-right wipes for "draw on" and "typewriter": where to cut the picture so
//! that part of it shows, preferring (or insisting on) empty columns between letters.

use super::canvas::Canvas;

/// How strictly a wipe may cut through lit pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Cut {
    /// Cut at an empty column if one is close to the target, otherwise exactly there.
    Loose,
    /// Only ever cut at empty columns (or show nothing / everything).
    Gaps,
}

/// The first column not shown when `reveal` (0..1) of the picture's ink is shown.
pub(crate) fn cut_column(c: &Canvas, reveal: f32, mode: Cut, n: usize) -> u32 {
    let Some((x0, x1)) = ink_span(c) else { return c.w };
    if reveal >= 1.0 {
        return c.w;
    }
    if reveal <= 0.0 {
        return 0;
    }
    let target = x0 as f32 + reveal * (x1 - x0) as f32;
    // Cutting at column e shows columns < e; an empty e means nothing lit is split.
    let mut candidates: Vec<u32> = (x0 + 1..x1).filter(|&x| c.column_empty(x)).collect();
    candidates.push(x0);
    candidates.push(x1);
    let nearest = candidates
        .iter()
        .copied()
        .min_by(|&a, &b| (a as f32 - target).abs().total_cmp(&(b as f32 - target).abs()).then(a.cmp(&b)))
        .unwrap_or(x1);
    match mode {
        Cut::Gaps => nearest,
        Cut::Loose => {
            // Half a step either way still looks like the right amount drawn.
            let slack = (x1 - x0) as f32 / (2.0 * n.max(1) as f32);
            if (nearest as f32 - target).abs() <= slack {
                nearest
            } else {
                target.round() as u32
            }
        }
    }
}

/// The first lit column and one past the last, if anything is lit.
fn ink_span(c: &Canvas) -> Option<(u32, u32)> {
    let first = (0..c.w).find(|&x| !c.column_empty(x))?;
    let last = (0..c.w).rev().find(|&x| !c.column_empty(x))?;
    Some((first, last + 1))
}

/// A copy of `c` with every column from `cut` on made transparent.
pub(crate) fn wipe(c: &Canvas, cut: u32) -> Canvas {
    let mut out = c.clone();
    for y in 0..c.h {
        for x in cut.min(c.w)..c.w {
            out.px[(y * c.w + x) as usize] = [0.0; 4];
        }
    }
    out
}
