// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! Chooses the soft pass radii and per-colour opacities that best reproduce the
//! measured halos, using the simulator's own dab model (so it holds for either
//! opacity model).

use crate::sim::{dab_alpha, DabModel};

/// The halo one line colour should get: target alpha at distance `x` (px from the
/// stroke centre line) with a weight per sample.
#[derive(Debug, Clone)]
pub struct Want {
    pub x: Vec<f32>,
    pub alpha: Vec<f32>,
    pub weight: Vec<f32>,
}

/// One soft pass: a radius shared by every line colour, an opacity per colour (0 = skip).
#[derive(Debug, Clone, PartialEq)]
pub struct Pass {
    pub radius: f32,
    pub opacity: Vec<f32>,
}

/// Opacity number `o` in hundredths: the in-game field takes two decimals.
fn op(o: usize) -> f32 {
    o as f32 / 100.0
}

/// Alpha at distance `x` from the centre of a long straight soft stroke.
pub fn cross_section(r: f32, opacity: f32, x: f32, dabs: &DabModel) -> f32 {
    const PHASES: usize = 4;
    if x >= r {
        return 0.0;
    }
    let step = (dabs.spacing * r).max(0.5);
    let n = (r / step).ceil() as i64 + 1;
    let mut sum = 0.0;
    for ph in 0..PHASES {
        let u = step * ph as f32 / PHASES as f32;
        let mut a = 0.0f32;
        for k in -n..=n {
            let s = k as f32 * step - u;
            let d = dab_alpha(super::HALO_BRUSH, r, opacity, x * x + s * s);
            a = if dabs.builds_up { a + d - a * d } else { a.max(d) };
        }
        sum += a;
    }
    sum / PHASES as f32
}

/// Best opacities (multiples of 0.01 up to `max_op`) for fixed radii, by coordinate
/// descent on the weighted squared alpha error. Returns (opacities, error).
fn fit_opacities(want: &Want, radii: &[f32], max_op: f32, dabs: &DabModel) -> (Vec<f32>, f32) {
    let nop = (max_op * 100.0).round() as usize;
    // table[p][o][i]: transmittance (1 - alpha) of pass p at opacity o, sample i.
    let table: Vec<Vec<Vec<f32>>> = radii
        .iter()
        .map(|&r| (0..=nop).map(|o| want.x.iter().map(|&x| 1.0 - cross_section(r, op(o), x, dabs)).collect()).collect())
        .collect();
    let err = |ops: &[usize]| -> f32 {
        (0..want.x.len())
            .map(|i| {
                let a = 1.0 - ops.iter().enumerate().map(|(p, &o)| table[p][o][i]).product::<f32>();
                want.weight[i] * (a - want.alpha[i]).powi(2)
            })
            .sum()
    };
    let mut ops = vec![0usize; radii.len()];
    let mut best = err(&ops);
    for _ in 0..8 {
        let before = best;
        for p in 0..radii.len() {
            for o in 0..=nop {
                let old = ops[p];
                ops[p] = o;
                let e = err(&ops);
                if e < best - 1e-9 {
                    best = e;
                } else {
                    ops[p] = old;
                }
            }
        }
        if best >= before - 1e-9 {
            break;
        }
    }
    (ops.iter().map(|&o| op(o)).collect(), best)
}

/// Radii `outer, outer*ratio, ...` (never below `r_min`) for `passes` passes.
fn ladder(outer: f32, ratio: f32, passes: usize, r_min: f32) -> Vec<f32> {
    let mut out: Vec<f32> = (0..passes).map(|p| (outer * ratio.powi(p as i32) * 10.0).round() / 10.0).map(|r| r.max(r_min)).collect();
    out.dedup();
    out
}

/// Searches outer radius and ratio (shared by all colours) and per-colour opacities.
/// Passes no colour needs are dropped.
pub fn fit(wants: &[Want], r_range: (f32, f32), passes: usize, max_op: f32, dabs: &DabModel) -> Vec<Pass> {
    let (r_min, r_max) = r_range;
    let mut best: Option<(f32, Vec<f32>, Vec<Vec<f32>>)> = None;
    let mut outer = r_max;
    while outer >= (2.0 * r_min).max(2.0) {
        for ratio in [0.35, 0.5, 0.65] {
            let radii = ladder(outer, ratio, passes.max(1), r_min);
            let fits: Vec<(Vec<f32>, f32)> = wants.iter().map(|w| fit_opacities(w, &radii, max_op, dabs)).collect();
            let e: f32 = fits.iter().map(|f| f.1).sum();
            if best.as_ref().is_none_or(|b| e < b.0) {
                best = Some((e, radii, fits.into_iter().map(|f| f.0).collect()));
            }
        }
        outer -= 0.5;
    }
    let Some((_, radii, ops)) = best else { return Vec::new() };
    radii
        .iter()
        .enumerate()
        .map(|(p, &radius)| Pass { radius, opacity: ops.iter().map(|o| o[p]).collect() })
        .filter(|p| p.opacity.iter().any(|&o| o > 0.0))
        .collect()
}
