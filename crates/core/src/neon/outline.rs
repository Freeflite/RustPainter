// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! Outline style: each colour becomes neon tubes.
//! * Thin parts (up to about 2.5 smallest radii thick) become centre lines.
//! * Wide parts become their boundary, traced as a line sitting just inside the shape
//!   (the next size up where the part is roomy). Where two colours meet, the smaller one
//!   draws the shared edge, so it isn't doubled.
//! * Strokes that would add little (stubs at corners, scraps) are dropped.
//!
//! Colours with the most cells go first, so small details land on top.

use super::morph::{inside_dist2, opened_from};
use super::order::order_strokes;
use super::regions::{nbrs, regions};
use super::{NeonStep, NeonTool};
use crate::color::Rgb;
use crate::geom::{self, dist2, simplify, Pt};
use crate::glow::skeleton::{thin, trace};
use std::f32::consts::PI;

/// Parts up to this thick, in smallest radii, are lines.
const THIN: f32 = 2.5;
/// A wide part at least this deep, in size-1 radii, gets size-1 boundary tubes.
const ROOMY: f32 = 3.0;
/// A stroke must newly cover this many smallest dabs' worth of its colour's cells.
const KEEP: f32 = 0.5;

/// A tube to paint: centre line and size.
struct Tube {
    pts: Vec<Pt>,
    size: usize,
}

pub(super) fn outline_steps(target: &[u16], w: usize, h: usize, palette: &[Rgb], radii: &[f32; 4]) -> Vec<NeonStep> {
    let n = palette.len();
    let mut area = vec![0usize; n];
    for &v in target.iter().filter(|&&v| (v as usize) < n) {
        area[v as usize] += 1;
    }
    let mut colours: Vec<usize> = (0..n).filter(|&c| area[c] > 0).collect();
    colours.sort_by_key(|&c| std::cmp::Reverse(area[c]));
    let mut steps = Vec::new();
    let mut pen = [w as f32 / 2.0, h as f32 / 2.0];
    for (k, &c) in colours.iter().enumerate() {
        let tubes = colour_tubes(target, w, h, c, &area, radii);
        // Alternate the size order, so neighbouring colours share a size across the change.
        for size in if k % 2 == 0 { [1, 0] } else { [0, 1] } {
            let strokes: Vec<Vec<Pt>> = tubes.iter().filter(|t| t.size == size).map(|t| t.pts.clone()).collect();
            if !strokes.is_empty() {
                let strokes = order_strokes(strokes, &mut pen, radii[size]);
                steps.push(NeonStep { tool: NeonTool::Brush, size, color: palette[c], strokes });
            }
        }
    }
    steps
}

fn colour_tubes(target: &[u16], w: usize, h: usize, c: usize, area: &[usize], radii: &[f32; 4]) -> Vec<Tube> {
    let mask: Vec<bool> = target.iter().map(|&v| v as usize == c).collect();
    let d2 = inside_dist2(&mask, w, h);
    let wide = opened_from(&mask, &d2, w, h, THIN * radii[0] / 2.0);
    // Inset boundary of each wide part, with the tube size that fits it.
    let mut inner = vec![None::<usize>; w * h];
    for part in regions(w, h, true, |i| wide[i].then_some(0)) {
        let deep = part.iter().map(|&i| d2[i]).fold(0.0, f32::max).sqrt();
        let size = usize::from(deep >= ROOMY * radii[1]);
        // Inset by the radius plus the straightening tolerance, so the tube stays inside.
        let inset = radii[size] + tolerance(radii[size]);
        part.iter().filter(|&&i| d2[i] > inset * inset).for_each(|&i| inner[i] = Some(size));
    }
    let mut tubes = Vec::new();
    for size in [1, 0] {
        let ring: Vec<bool> = (0..w * h)
            .map(|i| inner[i] == Some(size) && nbrs(i, w, h, false).any(|j| inner[j].is_none()) && owns_edge(i, target, w, h, c, area, radii[size] + 1.5))
            .collect();
        let mut paths = trace(&thin(&ring, w, h), w, h);
        paths.sort_by_key(|p| std::cmp::Reverse(p.len()));
        tubes.extend(paths.into_iter().map(|pts| Tube { pts, size }));
    }
    // Centre lines of the thin parts, skipping scraps (the stair-step corners wide parts
    // leave at their edges).
    let mut lines: Vec<bool> = (0..w * h).map(|i| mask[i] && !wide[i]).collect();
    let scrap = (KEEP * PI * radii[0] * radii[0]) as usize;
    for g in regions(w, h, true, |i| lines[i].then_some(0)) {
        if g.len() < scrap {
            g.iter().for_each(|&i| lines[i] = false);
        }
    }
    let mut paths = trace(&thin(&lines, w, h), w, h);
    paths.sort_by_key(|p| std::cmp::Reverse(p.len()));
    tubes.extend(paths.into_iter().map(|pts| Tube { pts, size: 0 }));
    keep_useful(tubes, &mask, w, h, radii)
}

/// Whether colour `c` draws the edge near cell `i`: some cell within `reach` is off, off
/// the grid, or another colour at least as big as `c`.
fn owns_edge(i: usize, target: &[u16], w: usize, h: usize, c: usize, area: &[usize], reach: f32) -> bool {
    let (x, y) = ((i % w) as i64, (i / w) as i64);
    let k = reach.ceil() as i64;
    for dy in -k..=k {
        for dx in -k..=k {
            if (dx * dx + dy * dy) as f32 > reach * reach {
                continue;
            }
            let (nx, ny) = (x + dx, y + dy);
            if nx < 0 || ny < 0 || nx >= w as i64 || ny >= h as i64 {
                return true;
            }
            let v = target[ny as usize * w + nx as usize] as usize;
            if v != c && area.get(v).is_none_or(|&a| a >= area[c]) {
                return true;
            }
        }
    }
    false
}

/// How far a tube of radius `r` may be straightened, in cells.
fn tolerance(r: f32) -> f32 {
    (0.35 * r).clamp(0.5, 1.2)
}

/// Straightens and closes each tube, then keeps those that newly cover enough of the
/// colour's cells, in order.
fn keep_useful(tubes: Vec<Tube>, mask: &[bool], w: usize, h: usize, radii: &[f32; 4]) -> Vec<Tube> {
    let need = (KEEP * PI * radii[0] * radii[0]).max(1.0) as usize;
    let mut covered = vec![false; w * h];
    let mut stamp = vec![0u32; w * h];
    let mut out = Vec::new();
    for (k, t) in tubes.into_iter().enumerate() {
        let r = radii[t.size];
        let mut pts = simplify(&t.pts, tolerance(r));
        if t.pts.len() > 4 && dist2(t.pts[0], t.pts[t.pts.len() - 1]) <= 2.0 {
            pts.push(pts[0]);
        }
        let mut fresh = 0;
        geom::stroke(w, h, &pts, r, |i| {
            if mask[i] && !covered[i] && stamp[i] != k as u32 + 1 {
                stamp[i] = k as u32 + 1;
                fresh += 1;
            }
        });
        if fresh >= need {
            geom::stroke(w, h, &pts, r, |i| covered[i] = true);
            out.push(Tube { pts, size: t.size });
        }
    }
    out
}
