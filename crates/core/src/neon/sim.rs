// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! Simulating a frame: replaying its steps onto a starting state with the same round-brush
//! geometry the planner uses, and comparing the result with the target.

use super::{NeonStep, NeonTool};
use crate::color::{nearest, oklab, Lab, Rgb};
use crate::geom;

/// The frame after painting `steps` over `start` (lit colour per cell, None = off).
pub(super) fn replay(start: &[Option<Rgb>], w: usize, h: usize, steps: &[NeonStep], radii: &[f32; 4]) -> Vec<Option<Rgb>> {
    let mut cur = start.to_vec();
    for s in steps {
        let paint = match s.tool {
            NeonTool::Brush => Some(s.color),
            NeonTool::Eraser => None,
        };
        let r = radii[s.size.min(3)];
        for st in s.strokes.iter().filter(|st| !st.is_empty()) {
            geom::stroke(w, h, st, r, |i| cur[i] = paint);
        }
    }
    cur
}

/// Palette index per cell (`palette.len()` = off); colours not in the palette get the
/// nearest entry.
pub(super) fn to_index(res: &[Option<Rgb>], palette: &[Rgb]) -> Vec<u16> {
    let off = palette.len() as u16;
    let labs: Vec<Lab> = palette.iter().map(|&c| oklab(c)).collect();
    res.iter()
        .map(|c| match c {
            None => off,
            Some(c) => match palette.iter().position(|p| p == c) {
                Some(k) => k as u16,
                None if labs.is_empty() => off,
                None => nearest(&labs, oklab(*c)) as u16,
            },
        })
        .collect()
}

/// What a target cell should look like.
pub(super) fn expected(t: u16, palette: &[Rgb]) -> Option<Rgb> {
    palette.get(t as usize).copied()
}

/// Cells whose result differs from the target (wrong colour, lit or off).
pub(super) fn wrong(target: &[u16], res: &[Option<Rgb>], palette: &[Rgb]) -> usize {
    target.iter().zip(res).filter(|(&t, r)| expected(t, palette) != **r).count()
}

/// Cells the target lights that the result doesn't light in their colour.
pub(super) fn missed(target: &[u16], res: &[Option<Rgb>], palette: &[Rgb]) -> usize {
    target.iter().zip(res).filter(|(&t, r)| expected(t, palette).is_some_and(|c| **r != Some(c))).count()
}
