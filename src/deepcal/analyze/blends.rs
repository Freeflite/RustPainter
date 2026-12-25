// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! How colours mix: six inks over twelve base colours at four opacities, all with the
//! hard brush. One coverage per opacity has to explain every pair, and that only works
//! in the colour space the game really mixes in, so trying both spaces tells which.

use super::load::Captured;
use super::read::{Reader, Space};
use super::screen::Response;
use serde::Serialize;

/// One opacity's best coverage in each space, and how far off it leaves the colours.
#[derive(Debug, Clone, Serialize)]
pub struct BlendRow {
    pub opacity: f32,
    pub tests: usize,
    /// Coverage that fits best: [typed, linear].
    pub alpha: [f32; 2],
    /// Mean miss of the mixed colours, in 0..255 steps: [typed, linear].
    pub miss: [f32; 2],
}

#[derive(Debug, Clone, Serialize)]
pub struct Blends {
    pub rows: Vec<BlendRow>,
    /// The space that explains the mixes best (typed when nothing was measured).
    pub space: Space,
    /// The pairs the best space explains worst: base, ink, opacity, miss.
    pub worst: Vec<([u8; 3], [u8; 3], f32, f32)>,
}

struct Mix {
    under: [u8; 3],
    ink: [u8; 3],
    opacity: f32,
    /// The measured colour, as typed values 0..1.
    seen: [f32; 3],
}

pub fn analyze(caps: &[Captured], resp: &Response, off: [f32; 2]) -> Blends {
    let mut mixes = Vec::new();
    for cap in caps.iter().filter(|c| c.sheet.name == "blends") {
        for t in &cap.sheet.tests {
            let Some(under) = t.under else { continue };
            let [cx, cy] = t.strokes[0][0];
            let (cx, cy) = ((cx as f32 + off[0]).round() as i32, (cy as f32 + off[1]).round() as i32);
            let h = (t.radius_px * 0.35) as i32;
            let seen = resp.typed3(cap.after.mean([cx - h, cy - h, 2 * h + 1, 2 * h + 1]));
            mixes.push(Mix { under, ink: t.set.color, opacity: t.set.opacity, seen });
        }
    }
    let mut ops: Vec<f32> = mixes.iter().map(|m| m.opacity).collect();
    ops.sort_by(f32::total_cmp);
    ops.dedup();
    let spaces = [Space::Typed, Space::Linear];
    let rows: Vec<BlendRow> = ops
        .iter()
        .map(|&o| {
            let at: Vec<&Mix> = mixes.iter().filter(|m| m.opacity == o).collect();
            let fit = spaces.map(|s| fit_alpha(&at, &Reader { resp, space: s }));
            BlendRow { opacity: o, tests: at.len(), alpha: fit.map(|f| f.0), miss: fit.map(|f| f.1) }
        })
        .collect();
    let total = |k: usize| rows.iter().map(|r| r.miss[k] * r.tests as f32).sum::<f32>();
    let space = if !rows.is_empty() && total(1) < total(0) { Space::Linear } else { Space::Typed };
    let k = usize::from(space == Space::Linear);
    let mut worst: Vec<([u8; 3], [u8; 3], f32, f32)> = mixes
        .iter()
        .filter_map(|m| {
            let row = rows.iter().find(|r| r.opacity == m.opacity)?;
            Some((m.under, m.ink, m.opacity, miss(m, row.alpha[k], &Reader { resp, space })))
        })
        .collect();
    worst.sort_by(|a, b| b.3.total_cmp(&a.3));
    worst.truncate(6);
    Blends { rows, space, worst }
}

/// The one coverage that best explains every mix at an opacity, and its mean miss.
fn fit_alpha(mixes: &[&Mix], r: &Reader) -> (f32, f32) {
    let (mut num, mut den) = (0.0, 0.0);
    for m in mixes {
        let (u, c) = (r.hex(m.under), r.hex(m.ink));
        let s = m.seen.map(|t| r.space.encode(t));
        for k in 0..3 {
            num += (s[k] - u[k]) * (c[k] - u[k]);
            den += (c[k] - u[k]) * (c[k] - u[k]);
        }
    }
    let alpha = if den > 0.0 { num / den } else { 0.0 };
    let total: f32 = mixes.iter().map(|m| miss(m, alpha, r)).sum();
    (alpha, total / mixes.len().max(1) as f32)
}

/// How far the mix at `alpha` is from what was seen: the worst channel, 0..255 steps.
fn miss(m: &Mix, alpha: f32, r: &Reader) -> f32 {
    let p = r.mix(m.under, m.ink, alpha);
    (0..3).map(|k| (p[k] - m.seen[k]).abs()).fold(0.0, f32::max) * 255.0
}
