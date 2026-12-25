// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! Textured drags: soft and textured brushes along a line at five spacings and three
//! sizes (and the hard and square brushes at wide spacings). For each: how much of the
//! band the stroke covers, how wide it really is, and whether it stays unbroken.

use super::load::Captured;
use super::read::{Cover, Reader};
use crate::deepcal::spec::{Brush, Test};
use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct Stroke {
    pub brush: Brush,
    pub spacing: f32,
    pub radius_px: f32,
    /// Mean coverage within half a radius of the line.
    pub core: f32,
    /// Total coverage across the line / (2 x expected radius): the stroke's real width.
    pub width_ratio: f32,
    /// Share of the line's length where the core is at least half covered.
    pub unbroken: f32,
}

pub fn analyze(caps: &[Captured], r: &Reader, off: [f32; 2]) -> Vec<Stroke> {
    let mut out = Vec::new();
    for cap in caps.iter().filter(|c| c.sheet.name == "textures") {
        for t in &cap.sheet.tests {
            if let Some(c) = Cover::read(cap, t, r) {
                out.push(measure(&c, t, off));
            }
        }
    }
    out
}

fn measure(c: &Cover, t: &Test, off: [f32; 2]) -> Stroke {
    let pts = &t.strokes[0];
    let (a, b) = (pts[0][0].min(pts[pts.len() - 1][0]), pts[0][0].max(pts[pts.len() - 1][0]));
    let y = pts[0][1] as f32 + off[1];
    let re = t.radius_px;
    // Columns along the middle of the line, away from its rounded ends.
    let (x0, x1) = ((a as f32 + re + off[0]) as i32, (b as f32 - re + off[0]) as i32);
    let (mut core, mut width, mut whole, mut n) = (0.0, 0.0, 0.0, 0.0);
    for x in x0..=x1.max(x0) {
        let reach = (1.6 * re).ceil() as i32;
        let col: Vec<(f32, f32)> = (-reach..=reach).map(|dy| (dy as f32, c.at(x, (y + dy as f32).round() as i32))).collect();
        let mid: Vec<f32> = col.iter().filter(|(d, _)| d.abs() <= re / 2.0).map(|p| p.1).collect();
        let m = mid.iter().sum::<f32>() / mid.len().max(1) as f32;
        core += m;
        width += col.iter().map(|p| p.1.clamp(0.0, 1.0)).sum::<f32>();
        whole += f32::from(u8::from(m >= 0.5));
        n += 1.0;
    }
    let n = f32::max(n, 1.0);
    Stroke { brush: t.set.brush, spacing: t.set.spacing, radius_px: re, core: core / n, width_ratio: width / n / (2.0 * re), unbroken: whole / n }
}
