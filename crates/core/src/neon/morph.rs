// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! Round-brush shape tests on the grid: which cells of a shape a dab of a given radius can
//! cover without leaving the shape, and how deep inside a shape each cell lies.

use crate::edt::edt_sq;
use crate::geom::EPS;

/// Cells of `mask` some round dab of radius `r` covers while staying inside the mask,
/// measured the way the planner measures (the grid's edge doesn't block a dab).
pub(super) fn opened(mask: &[bool], w: usize, h: usize, r: f32) -> Vec<bool> {
    let outside: Vec<bool> = mask.iter().map(|&m| !m).collect();
    opened_from(mask, &edt_sq(&outside, w, h), w, h, r)
}

/// Like `opened`, given each cell's squared distance to the nearest cell outside the shape.
pub(super) fn opened_from(mask: &[bool], out_d2: &[f32], w: usize, h: usize, r: f32) -> Vec<bool> {
    let r2 = r * r;
    let centres: Vec<bool> = out_d2.iter().map(|&d| d > r2).collect();
    let to_centre = edt_sq(&centres, w, h);
    mask.iter().zip(&to_centre).map(|(&m, &d)| m && d <= r2 + EPS).collect()
}

/// Squared distance from each cell to the nearest cell outside `mask`, where everything
/// beyond the grid's edge counts as outside.
pub(super) fn inside_dist2(mask: &[bool], w: usize, h: usize) -> Vec<f32> {
    let (pw, ph) = (w + 2, h + 2);
    let mut outside = vec![true; pw * ph];
    for y in 0..h {
        for x in 0..w {
            outside[(y + 1) * pw + x + 1] = !mask[y * w + x];
        }
    }
    let d = edt_sq(&outside, pw, ph);
    (0..w * h).map(|i| d[(i / w + 1) * pw + i % w + 1]).collect()
}
