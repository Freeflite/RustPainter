// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! Fine-tunes glow opacities on the whole image. Glows of nearby lines and colours add
//! up, which the per-colour halo fit can't see, so each step's opacity is adjusted by
//! coordinate descent on the rendered result (mean Oklab distance, like `sim::mean_error`).

use crate::color::{dist2, oklab, Lab, Rgb};
use crate::planner::Step;
use crate::sim::{DabModel, StrokeMask};
use image::RgbImage;

/// Most pixels the error is measured on.
const MAX_PIXELS: usize = 12_000;

fn rgb(c: Rgb) -> [f32; 3] {
    [c[0] as f32, c[1] as f32, c[2] as f32]
}

/// Alpha map of one step: its strokes composite one after another.
fn step_alpha(step: &Step, dabs: &DabModel, mask: &mut StrokeMask, out: &mut [f32]) {
    out.fill(0.0);
    for s in &step.strokes {
        mask.paint(step, s, dabs);
        for &i in &mask.touched {
            let a = mask.alpha[i];
            out[i] += a - out[i] * a;
        }
        mask.clear();
    }
}

struct Scene {
    /// Pixels the glow reaches that stay background (lines cover the rest).
    region: Vec<usize>,
    /// What those pixels should look like.
    want: Vec<Lab>,
    bg: [f32; 3],
    colors: Vec<[f32; 3]>,
    alphas: Vec<Vec<f32>>,
}

impl Scene {
    fn error(&self) -> f64 {
        let mut e = 0.0;
        for (&i, want) in self.region.iter().zip(&self.want) {
            let mut p = self.bg;
            for (c, a) in self.colors.iter().zip(&self.alphas) {
                for ch in 0..3 {
                    p[ch] += (c[ch] - p[ch]) * a[i];
                }
            }
            e += dist2(oklab(p.map(|v| v.round().clamp(0.0, 255.0) as u8)), *want).sqrt() as f64;
        }
        e
    }
}

/// What the glow steps should reproduce.
pub struct Goal<'a> {
    /// The hard-brush planner's target (glow pixels as background).
    pub target: &'a [u16],
    pub background: usize,
    pub palette: &'a [Rgb],
    /// The image fitted to the canvas.
    pub source: &'a RgbImage,
    /// Scales the glow strength (1 = match the source).
    pub strength: f32,
}

/// Re-picks each step's opacity among multiples of 0.01 (0 drops the step, at most
/// `caps[step]`); expects steps already at such values. Matches the source on the
/// pixels that stay background, after subtracting the mean colour of the
/// background the glow doesn't reach (texture, not glow).
pub fn refine(steps: &mut Vec<Step>, caps: &[f32], goal: &Goal, dabs: &DabModel) {
    let (source, target, bg) = (goal.source, goal.target, goal.background);
    let (w, h) = (source.width() as usize, source.height() as usize);
    let mut mask = StrokeMask::new(w, h);
    let mut alphas = vec![vec![0.0; w * h]; steps.len()];
    for (s, a) in steps.iter().zip(alphas.iter_mut()) {
        step_alpha(s, dabs, &mut mask, a);
    }
    let reached = |i: usize| alphas.iter().any(|a| a[i] > 0.0);
    let is_bg = |i: usize| target[i] as usize == bg;
    let src: Vec<[f32; 3]> = source.pixels().map(|p| rgb(p.0)).collect();
    let outside: Vec<usize> = (0..w * h).filter(|&i| is_bg(i) && !reached(i)).collect();
    let bgc = rgb(goal.palette[bg]);
    let mut floor = [0.0f32; 3];
    for &i in &outside {
        (0..3).for_each(|ch| floor[ch] += (src[i][ch] - bgc[ch]) / outside.len() as f32);
    }
    // The glow is smooth: a sample of up to ~MAX_PIXELS pixels judges it as well.
    let region: Vec<usize> = (0..w * h).filter(|&i| is_bg(i) && reached(i)).collect();
    let region: Vec<usize> = region.iter().copied().step_by(region.len().div_ceil(MAX_PIXELS).max(1)).collect();
    let to_u8 = |v: f32| v.round().clamp(0.0, 255.0) as u8;
    let want = region.iter().map(|&i| oklab([0, 1, 2].map(|ch| to_u8(bgc[ch] + (src[i][ch] - bgc[ch] - floor[ch]).max(0.0) * goal.strength)))).collect();
    let colors = steps.iter().map(|s| rgb(goal.palette[s.color])).collect();
    let mut sc = Scene { region, want, bg: bgc, colors, alphas };
    // Opacity levels in hundredths, as the in-game field takes them (0 drops the step).
    let level = |o: f32| (o * 100.0).round() as u32;
    let caps: Vec<u32> = caps.iter().map(|&c| level(c).max(1)).collect();
    let mut levels: Vec<u32> = steps.iter().map(|s| level(s.opacity)).collect();
    let mut best = sc.error();
    for _ in 0..4 {
        let mut changed = false;
        for s in 0..steps.len() {
            let o = levels[s];
            let mut cands: Vec<u32> = [0.0, 0.5, 0.7, 0.85, 1.2, 1.4, 2.0].iter().map(|f| (o as f32 * f).round() as u32).collect();
            cands.extend([o.saturating_sub(1), o + 1]);
            for c in cands.into_iter().map(|c| if c > 0 { c.clamp(1, caps[s]) } else { 0 }) {
                if c == levels[s] {
                    continue;
                }
                steps[s].opacity = c as f32 / 100.0;
                let prev = sc.alphas[s].clone();
                step_alpha(&steps[s], dabs, &mut mask, &mut sc.alphas[s]);
                let e = sc.error();
                if e < best {
                    (best, changed, levels[s]) = (e, true, c);
                } else {
                    steps[s].opacity = levels[s] as f32 / 100.0;
                    sc.alphas[s] = prev;
                }
            }
        }
        if !changed {
            break;
        }
    }
    steps.retain(|s| s.opacity > 0.0);
}
