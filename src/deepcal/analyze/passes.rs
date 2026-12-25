// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! Opacity and passes: every brush at eight opacities, one to five times over, as spots,
//! as separate drags along a line and as one back-and-forth drag. Read from the middle
//! of each mark, this gives the coverage one pass really leaves at a typed opacity, and
//! tests the planner's rule for repeats: n passes of coverage a leave 1 - (1 - a)^n.

use super::load::Captured;
use super::read::{Cover, Reader};
use crate::deepcal::spec::{Brush, Shape, Test};
use serde::Serialize;

pub const MAX_PASSES: usize = 5;

#[derive(Debug, Clone, Serialize)]
pub struct Passes {
    pub brush: Brush,
    /// "spot", "line" or "zigzag".
    pub kind: &'static str,
    pub opacities: Vec<f32>,
    /// Coverage in the middle of the mark, per opacity, for 1..=5 passes.
    pub alpha: Vec<[Option<f32>; MAX_PASSES]>,
    /// Root-mean-square miss of "n passes leave 1 - (1 - a)^n" (a: one pass's coverage;
    /// for back-and-forth drags, one line pass's).
    pub stack_miss: Option<f32>,
    /// The same for "repeats add nothing".
    pub same_miss: Option<f32>,
}

pub fn kind(shape: Shape) -> (&'static str, u32) {
    match shape {
        Shape::Spot { passes } => ("spot", passes),
        Shape::Line { passes } => ("line", passes),
        Shape::Zigzag { passes } => ("zigzag", passes),
    }
}

/// Coverage in the middle of a test's mark: a disc for spots, a band along a line.
pub fn core_alpha(cover: &Cover, t: &Test, off: [f32; 2]) -> f32 {
    let xs = t.strokes.iter().flatten().map(|p| p[0]);
    let (a, b) = (xs.clone().min().unwrap_or(0) as f32, xs.max().unwrap_or(0) as f32);
    let y = t.strokes[0][0][1] as f32;
    let r = t.radius_px * 0.35;
    let centre = [(a + b) / 2.0 + off[0], y + off[1]];
    let half = (b - a) * 0.3;
    match t.shape {
        Shape::Spot { .. } => cover.mean_where(centre, |dx, dy| dx * dx + dy * dy <= r * r),
        _ => cover.mean_where(centre, |dx, dy| dx.abs() <= half && dy.abs() <= r),
    }
}

pub fn analyze(caps: &[Captured], r: &Reader, off: [f32; 2]) -> Vec<Passes> {
    // (brush, kind, opacity, passes) -> coverage.
    let mut seen: Vec<(Brush, &'static str, f32, u32, f32)> = Vec::new();
    for cap in caps.iter().filter(|c| c.sheet.name == "opacity") {
        for t in &cap.sheet.tests {
            if let Some(cover) = Cover::read(cap, t, r) {
                let (k, n) = kind(t.shape);
                seen.push((t.set.brush, k, t.set.opacity, n, core_alpha(&cover, t, off)));
            }
        }
    }
    let mut out = Vec::new();
    for brush in crate::deepcal::spec::ALL_BRUSHES {
        for k in ["spot", "line", "zigzag"] {
            let mine: Vec<_> = seen.iter().filter(|s| s.0 == brush && s.1 == k).collect();
            if mine.is_empty() {
                continue;
            }
            let mut opacities: Vec<f32> = mine.iter().map(|s| s.2).collect();
            opacities.sort_by(f32::total_cmp);
            opacities.dedup();
            let alpha: Vec<[Option<f32>; MAX_PASSES]> =
                opacities.iter().map(|&o| std::array::from_fn(|i| mine.iter().find(|s| s.2 == o && s.3 as usize == i + 1).map(|s| s.4))).collect();
            // One pass: this kind's own, or for back-and-forth drags a line's.
            let single = |o: f32| -> Option<f32> {
                let src = if k == "zigzag" { "line" } else { k };
                seen.iter().find(|s| s.0 == brush && s.1 == src && s.2 == o && s.3 == 1).map(|s| s.4)
            };
            let miss = |model: &dyn Fn(f32, usize) -> f32| -> Option<f32> {
                let mut e = Vec::new();
                for (oi, &o) in opacities.iter().enumerate() {
                    let Some(a1) = single(o) else { continue };
                    for n in 2..=MAX_PASSES {
                        if let Some(a) = alpha[oi][n - 1] {
                            e.push((a - model(a1.clamp(0.0, 1.0), n)).powi(2));
                        }
                    }
                }
                (!e.is_empty()).then(|| (e.iter().sum::<f32>() / e.len() as f32).sqrt())
            };
            let stack_miss = miss(&|a1, n| 1.0 - (1.0 - a1).powi(n as i32));
            let same_miss = miss(&|a1, _| a1);
            out.push(Passes { brush, kind: k, opacities, alpha, stack_miss, same_miss });
        }
    }
    out
}

/// One pass's coverage at `opacity` for a brush and kind, read off the measured table
/// (linear between measured opacities; None above the highest one measured).
pub fn one_pass(table: &[Passes], brush: Brush, kind: &str, opacity: f32) -> Option<f32> {
    let p = table.iter().find(|p| p.brush == brush && p.kind == kind)?;
    let pts: Vec<(f32, f32)> = p.opacities.iter().zip(&p.alpha).filter_map(|(&o, a)| a[0].map(|v| (o, v))).collect();
    let first = *pts.first()?;
    if opacity <= first.0 {
        return Some(first.1 * opacity / first.0.max(1e-6));
    }
    for w in pts.windows(2) {
        if opacity <= w[1].0 {
            let f = (opacity - w[0].0) / (w[1].0 - w[0].0);
            return Some(w[0].1 + f * (w[1].1 - w[0].1));
        }
    }
    None
}
