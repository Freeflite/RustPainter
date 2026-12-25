// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! Glow stroke paths: each line colour's centre lines, simplified per soft brush size.

use super::skeleton::{thin, trace};
use crate::geom::{polyline_len, simplify, Pt};

/// Centre lines of one line colour.
#[derive(Debug, Clone)]
pub struct LinePaths {
    pub color: usize,
    pub paths: Vec<Vec<Pt>>,
    /// Mean line thickness in pixels (area / centre-line length).
    pub width: f32,
}

pub fn line_paths(target: &[u16], w: usize, h: usize, color: usize) -> LinePaths {
    let mask: Vec<bool> = target.iter().map(|&t| t as usize == color).collect();
    let skel = thin(&mask, w, h);
    let area = mask.iter().filter(|&&b| b).count();
    let len = skel.iter().filter(|&&b| b).count();
    LinePaths { color, paths: trace(&skel, w, h), width: area as f32 / len.max(1) as f32 }
}

/// Strokes for a soft pass of radius `r`: centre lines straightened to within a small
/// fraction of `r` (a blurry glow hides it), pieces shorter than `r / 2` as one dab,
/// and pieces under `min_len` px dropped.
pub fn pass_strokes(paths: &[Vec<Pt>], r: f32, min_len: f32) -> Vec<Vec<Pt>> {
    let tol = (0.15 * r).clamp(0.5, 1.5);
    paths
        .iter()
        .filter_map(|p| {
            let len = polyline_len(p);
            if len < min_len {
                None
            } else if len < 0.5 * r {
                Some(vec![p[p.len() / 2]])
            } else {
                Some(simplify(p, tol))
            }
        })
        .collect()
}
