// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! The check: random brushes, sizes, opacities, colours, passes and bases, predicted
//! from what the other sheets taught and compared with what the game painted. The same
//! is done with the planner's built-in brushes (`rustpainter_core::brushes`), to show
//! whether they still hold.

use super::load::Captured;
use super::passes::{core_alpha, kind, one_pass, Passes};
use super::read::{Cover, Reader};
use crate::deepcal::spec::Brush;
use serde::Serialize;

/// One random test: what was painted, what it left, and the two predictions.
#[derive(Debug, Clone, Serialize)]
pub struct Row {
    pub id: usize,
    pub brush: Brush,
    pub opacity: f32,
    pub kind: &'static str,
    pub passes: u32,
    /// Coverage seen in the middle of the mark.
    pub seen: f32,
    /// Predicted coverage: from the measurements, and the built-in brushes.
    pub fitted: f32,
    pub built_in: f32,
    /// Colour misses of the two predictions, 0..255 steps.
    pub fitted_miss: f32,
    pub built_in_miss: f32,
}

#[derive(Debug, Clone, Serialize)]
pub struct Check {
    pub tests: usize,
    /// Mean colour miss, 0..255 steps: [measured models, built-in brushes].
    pub color_miss: [f32; 2],
    /// Mean coverage miss: [measured models, built-in brushes].
    pub alpha_miss: [f32; 2],
    /// The tests the measured models predict worst.
    pub worst: Vec<Row>,
}

pub fn analyze(caps: &[Captured], r: &Reader, off: [f32; 2], table: &[Passes]) -> Option<Check> {
    let mut rows = Vec::new();
    for cap in caps.iter().filter(|c| c.sheet.name == "random") {
        for t in &cap.sheet.tests {
            let Some(cover) = Cover::read(cap, t, r) else { continue };
            let (k, n) = kind(t.shape);
            let src = if k == "zigzag" { "line" } else { k };
            let Some(a1) = one_pass(table, t.set.brush, src, t.set.opacity) else { continue };
            // Separate strokes stack; going back and forth within one drag adds nothing.
            let reps = if k == "zigzag" { 1 } else { n as i32 };
            let stack = |a: f32| 1.0 - (1.0 - a.clamp(0.0, 1.0)).powi(reps);
            let seen = core_alpha(&cover, t, off);
            let m = t.set.brush.kind().model();
            let (fitted, built_in) = (stack(a1), stack(m.alpha(t.set.opacity, 0.0, 1.0)));
            let under = t.under.unwrap_or(cap.sheet.ground);
            let miss = |a: f32| {
                let (p, q) = (r.mix(under, t.set.color, a), r.mix(under, t.set.color, seen));
                (0..3).map(|c| (p[c] - q[c]).abs()).fold(0.0, f32::max) * 255.0
            };
            let (fitted_miss, built_in_miss) = (miss(fitted), miss(built_in));
            rows.push(Row { id: t.id, brush: t.set.brush, opacity: t.set.opacity, kind: k, passes: n, seen, fitted, built_in, fitted_miss, built_in_miss });
        }
    }
    if rows.is_empty() {
        return None;
    }
    let mean = |f: &dyn Fn(&Row) -> f32| rows.iter().map(f).sum::<f32>() / rows.len() as f32;
    let color_miss = [mean(&|r| r.fitted_miss), mean(&|r| r.built_in_miss)];
    let alpha_miss = [mean(&|r| (r.fitted - r.seen).abs()), mean(&|r| (r.built_in - r.seen).abs())];
    let tests = rows.len();
    rows.sort_by(|a, b| (b.fitted - b.seen).abs().total_cmp(&(a.fitted - a.seen).abs()));
    rows.truncate(8);
    Some(Check { tests, color_miss, alpha_miss, worst: rows })
}
