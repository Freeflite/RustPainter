// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! How typed colours show on screen. The sign is drawn with the game's lighting, and
//! HDR and tone mapping change what a screenshot holds, so screen colours are never
//! taken at face value. The solid colours the sheets painted (the ground, every base
//! colour, full-strength hard marks) teach, channel by channel, the screen value each
//! typed value shows as; marks are then read back through the inverse.

use super::load::Captured;
use crate::deepcal::spec::{Brush, Shape};

/// A typed colour and the screen colour it showed as.
#[derive(Debug, Clone, Copy)]
pub struct Sample {
    pub hex: [u8; 3],
    pub screen: [f32; 3],
}

/// Typed channel value (0..255) to screen value (0..1), per channel, never decreasing.
pub struct Response {
    lut: [[f32; 256]; 3],
    /// The typed values the samples spanned, per channel: reading back never goes
    /// beyond them (below the darkest sample the screen only says "at most this").
    range: [(u8, u8); 3],
}

impl Response {
    /// The best never-decreasing fit through the samples, per channel.
    pub fn fit(samples: &[Sample]) -> Self {
        let mut lut = [[0.0; 256]; 3];
        let mut range = [(0, 255); 3];
        for (c, out) in lut.iter_mut().enumerate() {
            let pts: Vec<(u8, f32)> = samples.iter().map(|s| (s.hex[c], s.screen[c])).collect();
            *out = monotone_lut(&pts);
            if let (Some(lo), Some(hi)) = (pts.iter().map(|p| p.0).min(), pts.iter().map(|p| p.0).max()) {
                range[c] = (lo, hi);
            }
        }
        Self { lut, range }
    }

    pub fn screen(&self, hex: [u8; 3]) -> [f32; 3] {
        std::array::from_fn(|c| self.lut[c][hex[c] as usize])
    }

    /// The typed value (0..1) that shows as screen value `s` in channel `c`.
    pub fn typed(&self, c: usize, s: f32) -> f32 {
        let (l, (lo, hi)) = (&self.lut[c], self.range[c]);
        if s <= l[lo as usize] {
            return lo as f32 / 255.0;
        }
        if s >= l[hi as usize] {
            return hi as f32 / 255.0;
        }
        let v = l.partition_point(|&y| y < s).clamp(1, 255);
        let (a, b) = (l[v - 1], l[v]);
        let f = if b > a { (s - a) / (b - a) } else { 0.0 };
        (v as f32 - 1.0 + f) / 255.0
    }

    pub fn typed3(&self, s: [f32; 3]) -> [f32; 3] {
        std::array::from_fn(|c| self.typed(c, s[c]))
    }

    /// The typed value from which channel `c` shows no brighter (the screen saturates).
    pub fn clips_from(&self, c: usize) -> Option<u8> {
        let l = &self.lut[c];
        let top = l[255];
        let v = l.iter().position(|&y| y >= top - 0.5 / 255.0)?;
        (v < 250).then_some(v as u8)
    }
}

/// Isotonic (never decreasing) regression through (x, y) points, as a 256-entry table:
/// linear between the fitted points, flat beyond them.
fn monotone_lut(pts: &[(u8, f32)]) -> [f32; 256] {
    // Mean per distinct x, then pool adjacent violators.
    let mut sums = [(0.0f64, 0u32); 256];
    for &(x, y) in pts {
        sums[x as usize].0 += y as f64;
        sums[x as usize].1 += 1;
    }
    let mut blocks: Vec<(f64, f64, f64)> = Vec::new(); // (x mean, y mean, weight)
    for (x, &(s, n)) in sums.iter().enumerate() {
        if n == 0 {
            continue;
        }
        // Weight by sqrt(count): many copies of one colour shouldn't drown the rest.
        let w = (n as f64).sqrt();
        blocks.push((x as f64, s / n as f64, w));
        while blocks.len() > 1 && blocks[blocks.len() - 2].1 > blocks[blocks.len() - 1].1 {
            let (b, a) = (blocks.pop().expect("two blocks"), blocks.pop().expect("two blocks"));
            let w = a.2 + b.2;
            blocks.push(((a.0 * a.2 + b.0 * b.2) / w, (a.1 * a.2 + b.1 * b.2) / w, w));
        }
    }
    if blocks.is_empty() {
        return std::array::from_fn(|v| v as f32 / 255.0);
    }
    std::array::from_fn(|v| {
        let v = v as f64;
        let i = blocks.partition_point(|b| b.0 < v);
        let y = if i == 0 {
            blocks[0].1
        } else if i == blocks.len() {
            blocks[i - 1].1
        } else {
            let (a, b) = (blocks[i - 1], blocks[i]);
            a.1 + (b.1 - a.1) * (v - a.0) / (b.0 - a.0)
        };
        y as f32
    })
}

/// Every solid colour on the captured sheets.
pub fn samples(caps: &[Captured]) -> Vec<Sample> {
    let mut out = Vec::new();
    for cap in caps {
        let g = &cap.ground;
        for (fx, fy) in (0..4).flat_map(|i| (0..4).map(move |j| (i, j))) {
            let (x, y) = (g.w * (2 * fx + 1) / 8 - 8, g.h * (2 * fy + 1) / 8 - 8);
            out.push(Sample { hex: cap.sheet.ground, screen: g.mean([x, y, 16, 16]) });
        }
        for t in &cap.sheet.tests {
            if let (Some(under), Some(b)) = (t.under, cap.bases.as_ref()) {
                let [x, y, w, h] = t.cell;
                out.push(Sample { hex: under, screen: b.mean([x + w / 4, y + h / 4, w / 2, h / 2]) });
            }
            let solid = matches!(t.shape, Shape::Spot { .. }) && t.set.opacity >= 0.995 && matches!(t.set.brush, Brush::Hard | Brush::Square);
            if solid && t.radius_px >= 10.0 {
                let [cx, cy] = t.strokes[0][0];
                let h = (t.radius_px * 0.35) as i32;
                out.push(Sample { hex: t.set.color, screen: cap.after.mean([cx - h, cy - h, 2 * h + 1, 2 * h + 1]) });
            }
        }
    }
    out
}

/// How well the fit explains the samples: mean and 95th-percentile miss, in 0..255 steps.
pub fn fit_error(r: &Response, samples: &[Sample]) -> (f32, f32) {
    let mut e: Vec<f32> = samples
        .iter()
        .map(|s| {
            let p = r.screen(s.hex);
            (0..3).map(|c| (p[c] - s.screen[c]).abs()).fold(0.0, f32::max) * 255.0
        })
        .collect();
    if e.is_empty() {
        return (0.0, 0.0);
    }
    e.sort_by(f32::total_cmp);
    let mean = e.iter().sum::<f32>() / e.len() as f32;
    (mean, e[(e.len() * 95 / 100).min(e.len() - 1)])
}

/// The spread (max - min, 0..255) of a colour across the canvas: lighting differences.
pub fn spread(samples: &[Sample], hex: [u8; 3]) -> Option<f32> {
    let v: Vec<f32> = samples.iter().filter(|s| s.hex == hex).map(|s| s.screen.iter().sum::<f32>() / 3.0).collect();
    (v.len() >= 4).then(|| (v.iter().cloned().fold(f32::MIN, f32::max) - v.iter().cloned().fold(f32::MAX, f32::min)) * 255.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn learns_a_brightening_curve_and_inverts_it() {
        let curve = |v: u8| ((v as f32 / 255.0).powf(0.7) * 0.9 + 0.08).min(1.0);
        let samples: Vec<Sample> = (0..=255u8).step_by(3).map(|v| Sample { hex: [v, 255 - v, v / 2], screen: [curve(v), curve(255 - v), curve(v / 2)] }).collect();
        let r = Response::fit(&samples);
        for v in [0u8, 40, 128, 200, 255] {
            assert!((r.screen([v; 3])[0] - curve(v)).abs() < 0.01, "{v}");
            assert!((r.typed(0, curve(v)) - v as f32 / 255.0).abs() < 0.01, "{v}");
        }
        assert!(r.clips_from(0).is_none());
    }

    #[test]
    fn noise_never_makes_the_curve_go_down() {
        let samples: Vec<Sample> = (0..=255u8).map(|v| Sample { hex: [v; 3], screen: [v as f32 / 255.0 + if v % 2 == 0 { 0.03 } else { -0.03 }; 3] }).collect();
        let r = Response::fit(&samples);
        assert!((0..255).all(|v| r.lut[0][v] <= r.lut[0][v + 1]));
    }
}
