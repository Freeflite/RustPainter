// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! Glaze brushes: how rows of long strokes with one brush, size and opacity cover the
//! canvas, measured with the simulator's own dab model (so it holds for either opacity
//! model).
//!
//! Rows are `spacing` pixels apart and each owns a band of `spacing` pixel rows. Hard
//! rows sit `2 * floor(r) + 1` apart, so they tile without overlapping: separate strokes
//! composite, so overlaps would come out darker. Rows of a brush that fades out (medium,
//! soft) sit as far apart as keeps the combined coverage even.

use crate::planner::{BrushKind, Step};
use crate::sim::{DabModel, StrokeMask};

/// Soft rows may vary this much (relative to their mean) across a band.
const MAX_RIPPLE: f32 = 0.25;

/// One glaze brush: type and radius, with its row layout and coverage per opacity.
#[derive(Debug, Clone)]
pub struct Shape {
    pub kind: BrushKind,
    pub radius: f32,
    /// Distance between rows, in pixels.
    pub spacing: usize,
    /// `alpha[o]`: mean alpha inside a block of rows at typed opacity `o / 100`.
    pub alpha: Vec<f32>,
}

/// Alpha across a long straight stroke: `[d]` at `d` pixels from its centre line.
pub fn cross_section(kind: BrushKind, r: f32, opacity: f32, dabs: &DabModel) -> Vec<f32> {
    let reach = r.ceil() as usize + 1;
    let (w, h) = ((6.0 * r).ceil() as usize + 12, 2 * reach + 1);
    let mut m = StrokeMask::new(w, h);
    let step = Step { color: 0, radius: r, opacity, brush: kind, strokes: Vec::new() };
    let y = reach as f32;
    m.paint(&step, &[[r + 2.0, y], [w as f32 - r - 3.0, y]], dabs);
    // Averaged over a few columns, where the dabs fall differently.
    let cols = (w / 2 - 2)..=(w / 2 + 2);
    let n = cols.clone().count() as f32;
    (0..=reach).map(|d| cols.clone().map(|x| m.alpha[(reach + d) * w + x]).sum::<f32>() / n).collect()
}

/// Combined alpha of rows `s` apart at each offset `0..s` from one of them.
fn periodic(section: &[f32], s: usize) -> Vec<f32> {
    let reach = section.len() as i64 - 1;
    (0..s as i64)
        .map(|y| {
            let k = reach / s as i64 + 1;
            let clear: f32 = (-k..=k)
                .map(|j| (y - j * s as i64).abs())
                .filter(|&d| d <= reach)
                .map(|d| 1.0 - section[d as usize])
                .product();
            1.0 - clear
        })
        .collect()
}

fn mean(v: &[f32]) -> f32 {
    v.iter().sum::<f32>() / v.len().max(1) as f32
}

impl Shape {
    pub fn new(kind: BrushKind, r: f32, dabs: &DabModel) -> Self {
        let spacing = if !kind.model().flat() {
            let sec = cross_section(kind, r, 0.3, dabs);
            let even = |s: usize| {
                let a = periodic(&sec, s);
                let (lo, hi) = a.iter().fold((f32::MAX, 0.0f32), |(l, h), &v| (l.min(v), h.max(v)));
                hi - lo <= MAX_RIPPLE * mean(&a)
            };
            (1..=(2.0 * r).ceil() as usize).rev().find(|&s| even(s)).unwrap_or(1)
        } else {
            2 * r.floor() as usize + 1
        };
        let alpha = (0..=100).map(|o| if o == 0 { 0.0 } else { mean(&periodic(&cross_section(kind, r, o as f32 / 100.0, dabs), spacing)) }).collect();
        Self { kind, radius: r, spacing, alpha }
    }

    /// The typed opacity (two decimals) whose mean alpha is closest to `a`, if it is
    /// within 15% of it.
    pub fn opacity_for(&self, a: f32) -> Option<f32> {
        let o = (1..=100).min_by(|&x, &y| (self.alpha[x] - a).abs().total_cmp(&(self.alpha[y] - a).abs()))?;
        ((self.alpha[o] - a).abs() <= 0.15 * a).then_some(o as f32 / 100.0)
    }

    /// Mean alpha at typed opacity `op`.
    pub fn alpha_at(&self, op: f32) -> f32 {
        self.alpha[((op * 100.0).round() as usize).min(100)]
    }

    /// The pixel rows owned by the row through `y`: `y - before ..= y + after`.
    pub fn band(&self) -> (usize, usize) {
        ((self.spacing - 1) / 2, self.spacing / 2)
    }

    /// How far stroke ends are pulled in from the ends of the run they cover: the brush
    /// tip overhangs a stroke's ends by about its mean half-width over the band.
    pub fn inset(&self) -> f32 {
        (0.75 * self.radius).floor()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hard_rows_tile_and_keep_their_opacity() {
        let capped = DabModel { builds_up: false, ..DabModel::default() };
        let s = Shape::new(BrushKind::Hard, 4.2, &capped);
        assert_eq!((s.spacing, s.band()), (9, (4, 4)));
        assert!((s.alpha_at(0.25) - 0.25).abs() < 1e-6);
        assert_eq!(s.opacity_for(0.3), Some(0.3));
        // Building up, each pixel gets several dabs: a lower opacity gives the same alpha.
        let built = Shape::new(BrushKind::Hard, 4.2, &DabModel { builds_up: true, ..DabModel::default() });
        assert!(built.opacity_for(0.3).unwrap() < 0.15);
    }

    #[test]
    fn soft_rows_overlap_evenly() {
        let capped = DabModel { builds_up: false, ..DabModel::default() };
        let s = Shape::new(BrushKind::Soft, 8.0, &capped);
        assert!((4..=12).contains(&s.spacing), "{}", s.spacing);
        let a = periodic(&cross_section(BrushKind::Soft, 8.0, 0.3, &capped), s.spacing);
        let (lo, hi) = a.iter().fold((1.0f32, 0.0f32), |(l, h), &v| (l.min(v), h.max(v)));
        assert!(hi - lo <= MAX_RIPPLE * mean(&a) + 1e-6, "{a:?}");
        // The soft brush is faint: aim at half of what its rows reach at full opacity.
        let goal = 0.5 * s.alpha_at(1.0);
        let op = s.opacity_for(goal).unwrap();
        assert!((s.alpha_at(op) - goal).abs() < 0.1 * goal, "{op}: {} vs {goal}", s.alpha_at(op));
    }
}
