// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! Footprints: one full-strength click of each brush at each size. For each, the shape
//! of the mark (fitted as coverage = peak * (1 - (d/R)^2)^falloff, the form the planner
//! uses), its real size against the size the profile expects, the faint glow around
//! it, and whether repeated clicks leave the same stamp.

use super::load::Captured;
use super::read::{Cover, Reader};
use crate::deepcal::spec::{Brush, Shape, Test};
use serde::Serialize;

/// Profile samples per expected radius in the saved footprint (0..1.6 R).
pub const PROFILE_STEPS: usize = 32;
const FALLOFFS: [f32; 17] = [0.0, 0.05, 0.1, 0.2, 0.3, 0.4, 0.5, 0.75, 1.0, 1.5, 2.0, 2.5, 3.0, 4.0, 5.0, 6.0, 8.0];

#[derive(Debug, Clone, Serialize)]
pub struct Footprint {
    pub brush: Brush,
    /// The radius the profile's size mapping expects, screen px.
    pub radius_px: f32,
    pub size: f32,
    pub color: [u8; 3],
    pub copies: usize,
    /// Fitted edge radius / expected radius.
    pub r_ratio: f32,
    pub falloff: f32,
    pub peak: f32,
    /// Where coverage falls to half the peak, / expected radius.
    pub half_ratio: f32,
    /// Total coverage / the expected disc's area.
    pub area_ratio: f32,
    /// Mean coverage from 1.15 to 1.5 fitted radii: screen glow, or a faint tail.
    pub halo: f32,
    /// How different the copies are: 0 = the same stamp every time, 2 = nothing shared.
    pub repeat: Option<f32>,
    /// Mean coverage at d = k/PROFILE_STEPS * 1.6 expected radii.
    pub profile: Vec<f32>,
}

/// One copy of a footprint, for the picture.
pub struct Example {
    pub brush: Brush,
    pub radius_px: f32,
    pub cover: Cover,
    pub centre: [f32; 2],
}

/// Where marks land relative to the clicked point: the median offset of hard spots.
pub fn offset(caps: &[Captured], r: &Reader) -> [f32; 2] {
    let mut dx = Vec::new();
    let mut dy = Vec::new();
    for cap in caps {
        for t in cap.sheet.tests.iter().filter(|t| is_click(t, 1) && t.set.brush == Brush::Hard && t.radius_px >= 6.0) {
            if let Some(c) = Cover::read(cap, t, r).and_then(|c| c.centroid()) {
                dx.push(c[0] - t.strokes[0][0][0] as f32);
                dy.push(c[1] - t.strokes[0][0][1] as f32);
            }
        }
    }
    [median(&mut dx), median(&mut dy)]
}

/// Copies of one mark: each read, with the point it's centred on.
type Copies = Vec<(Cover, [f32; 2])>;

pub fn analyze(caps: &[Captured], r: &Reader, off: [f32; 2]) -> (Vec<Footprint>, Vec<Example>) {
    let mut groups: Vec<(&Test, Copies)> = Vec::new();
    for cap in caps.iter().filter(|c| matches!(c.sheet.name.as_str(), "spots" | "big-spots")) {
        for t in cap.sheet.tests.iter().filter(|t| is_click(t, 1) && t.set.opacity >= 0.995) {
            let Some(cover) = Cover::read(cap, t, r) else { continue };
            let centre = [t.strokes[0][0][0] as f32 + off[0], t.strokes[0][0][1] as f32 + off[1]];
            let same = |g: &Test| g.set.brush == t.set.brush && g.set.size == t.set.size && g.set.color == t.set.color;
            match groups.iter_mut().find(|g| same(g.0)) {
                Some(g) => g.1.push((cover, centre)),
                None => groups.push((t, vec![(cover, centre)])),
            }
        }
    }
    let mut prints = Vec::new();
    let mut examples = Vec::new();
    for (t, copies) in groups {
        prints.push(footprint(t, &copies));
        if t.set.color == [255; 3] {
            let (cover, centre) = copies.into_iter().next().expect("a group has a copy");
            examples.push(Example { brush: t.set.brush, radius_px: t.radius_px, cover, centre });
        }
    }
    prints.sort_by(|a, b| (a.brush, a.color != [255; 3], a.radius_px).partial_cmp(&(b.brush, b.color != [255; 3], b.radius_px)).expect("radii are numbers"));
    (prints, examples)
}

/// One click at full strength? (`passes` clicks on one spot.)
pub fn is_click(t: &Test, passes: u32) -> bool {
    t.shape == Shape::Spot { passes }
}

fn footprint(t: &Test, copies: &Copies) -> Footprint {
    let re = t.radius_px;
    let step = (re / 16.0).max(0.5);
    let rings = ((re * 1.6 + 3.0) / step).ceil() as usize;
    let profs: Vec<Vec<f32>> = copies.iter().map(|(c, ctr)| c.profile(*ctr, step, rings)).collect();
    let prof: Vec<f32> = (0..rings).map(|k| profs.iter().map(|p| p[k]).sum::<f32>() / profs.len() as f32).collect();
    let dist = |k: usize| (k as f32 + 0.5) * step;
    let (r_fit, falloff, peak) = fit_shape(&prof, step, re);
    let core = prof.iter().take(3).sum::<f32>() / prof.len().clamp(1, 3) as f32;
    let half = prof.iter().position(|&a| a < 0.5 * core).map_or(dist(rings - 1), |k| {
        if k == 0 {
            return dist(0);
        }
        let (a, b) = (prof[k - 1], prof[k]);
        dist(k - 1) + step * ((a - 0.5 * core) / (a - b).max(1e-6))
    });
    let in_ring = |lo: f32, hi: f32| {
        let ks: Vec<f32> = (0..rings).filter(|&k| dist(k) >= lo && dist(k) < hi).map(|k| prof[k]).collect();
        ks.iter().sum::<f32>() / ks.len().max(1) as f32
    };
    let ink = copies.iter().map(|(c, ctr)| c.mean_where(*ctr, |dx, dy| dx * dx + dy * dy <= (1.6 * re).powi(2)) * area_in(c, *ctr, 1.6 * re)).sum::<f32>() / copies.len() as f32;
    let profile = (0..=PROFILE_STEPS)
        .map(|i| {
            let d = i as f32 / PROFILE_STEPS as f32 * 1.6 * re;
            let k = ((d / step - 0.5).max(0.0) as usize).min(rings - 1);
            let f = (d / step - 0.5 - k as f32).clamp(0.0, 1.0);
            prof[k] + f * (prof[(k + 1).min(rings - 1)] - prof[k])
        })
        .collect();
    Footprint {
        brush: t.set.brush,
        radius_px: re,
        size: t.set.size,
        color: t.set.color,
        copies: copies.len(),
        r_ratio: r_fit / re,
        falloff,
        peak,
        half_ratio: half / re,
        area_ratio: ink / (std::f32::consts::PI * re * re),
        halo: in_ring(1.15 * r_fit, 1.5 * r_fit),
        repeat: repeat(copies, re),
        profile,
    }
}

/// Pixels of `c`'s cell within `radius` of `ctr`.
fn area_in(c: &Cover, ctr: [f32; 2], radius: f32) -> f32 {
    let mut n = 0.0;
    for v in 0..c.h {
        for u in 0..c.w {
            let (dx, dy) = ((c.x0 + u) as f32 - ctr[0], (c.y0 + v) as f32 - ctr[1]);
            if dx * dx + dy * dy <= radius * radius {
                n += 1.0;
            }
        }
    }
    n
}

/// Best edge radius, falloff and peak for a ring profile (rings `step` px wide).
pub fn fit_shape(prof: &[f32], step: f32, re: f32) -> (f32, f32, f32) {
    let mut best = (f32::MAX, re, 0.0, 1.0);
    for i in 0..=160 {
        let r = re * (0.4 + i as f32 * 0.01);
        for &f in &FALLOFFS {
            let model: Vec<f32> = (0..prof.len())
                .map(|k| {
                    let q = ((k as f32 + 0.5) * step / r).powi(2);
                    if q < 1.0 {
                        (1.0 - q).powf(f)
                    } else {
                        0.0
                    }
                })
                .collect();
            let w = |k: usize| (k as f32 + 0.5).sqrt();
            let (num, den) = (0..prof.len()).fold((0.0, 0.0), |s, k| (s.0 + w(k) * prof[k] * model[k], s.1 + w(k) * model[k] * model[k]));
            if den <= 0.0 {
                continue;
            }
            let peak = (num / den).clamp(0.0, 1.2);
            let err: f32 = (0..prof.len()).map(|k| w(k) * (prof[k] - peak * model[k]).powi(2)).sum();
            if err < best.0 {
                best = (err, r, f, peak);
            }
        }
    }
    (best.1, best.2, best.3)
}

/// Mean difference between copies within 1.3 radii of their centres, over their mean.
fn repeat(copies: &Copies, re: f32) -> Option<f32> {
    let reach = (1.3 * re).ceil() as i32;
    let mut scores = Vec::new();
    for i in 0..copies.len() {
        for j in i + 1..copies.len() {
            let ((a, ca), (b, cb)) = (&copies[i], &copies[j]);
            let (mut diff, mut sum) = (0.0, 0.0);
            for dy in -reach..=reach {
                for dx in -reach..=reach {
                    if (dx * dx + dy * dy) as f32 > (1.3 * re).powi(2) {
                        continue;
                    }
                    let p = a.at(ca[0].round() as i32 + dx, ca[1].round() as i32 + dy).clamp(0.0, 1.0);
                    let q = b.at(cb[0].round() as i32 + dx, cb[1].round() as i32 + dy).clamp(0.0, 1.0);
                    diff += (p - q).abs();
                    sum += (p + q) / 2.0;
                }
            }
            if sum > 0.0 {
                scores.push(diff / sum);
            }
        }
    }
    (!scores.is_empty()).then(|| scores.iter().sum::<f32>() / scores.len() as f32)
}

pub fn median(v: &mut [f32]) -> f32 {
    if v.is_empty() {
        return 0.0;
    }
    v.sort_by(f32::total_cmp);
    v[v.len() / 2]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fits_the_shape_it_was_given() {
        let (re, step) = (16.0, 1.0);
        for (r, f) in [(16.0, 0.0), (18.0, 2.0), (14.0, 1.0)] {
            let prof: Vec<f32> = (0..30)
                .map(|k| {
                    let q = ((k as f32 + 0.5) * step / r).powi(2);
                    if q < 1.0 {
                        0.9 * (1.0f32 - q).powf(f)
                    } else {
                        0.0
                    }
                })
                .collect();
            let (rf, ff, pk) = fit_shape(&prof, step, re);
            // Rings are `step` wide, so the edge is only known to within one.
            assert!((rf - r).abs() <= step && (ff - f).abs() < 0.01 && (pk - 0.9).abs() < 0.02, "{r} {f}: {rf} {ff} {pk}");
        }
    }
}
