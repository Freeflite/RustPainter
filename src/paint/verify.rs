// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! How a painted sign compares with its preview. The screenshot is lined up with the
//! preview (the shift whose brightness correlates best), its colours read back as typed
//! colours through a screen response learnt from the painting's own solid areas (the
//! screen never shows typed colours as they are), and the two compared from a step back
//! (`seen`), overall and per kind of stroke: solid, see-through (glazes, glows) and
//! texture flecks.

use crate::deepcal::analyze::screen::{Response, Sample};
use image::RgbImage;
use rustpainter_core::brushes::TEXTURED;
use rustpainter_core::color::{oklab, parse_hex, Rgb};
use rustpainter_core::planner::Plan;
use rustpainter_core::seen::{self, dist, lab, Blur};
use rustpainter_core::sim::{DabModel, Px, StrokeMask};

/// Farthest shift looked for, in screen pixels.
const MAX_SHIFT: i32 = 8;
/// Fewer solid cells than this and colours are taken as typed.
const MIN_SAMPLES: usize = 50;

/// One kind of stroke and how its cells came out.
#[derive(Debug, Clone)]
pub struct Part {
    pub name: &'static str,
    pub cells: usize,
    /// Mean step-back difference from the preview (Oklab).
    pub error: f32,
    /// Mean Oklab lightness painted minus preview: above 0 came out lighter.
    pub lighter: f32,
}

pub struct Verdict {
    /// Where the painting sits from where it should, in screen pixels (x right, y down).
    pub shift: (i32, i32),
    /// Mean step-back difference from the preview (Oklab).
    pub error: f32,
    pub parts: Vec<Part>,
    /// The painting read back as typed colours, one pixel per plan cell.
    pub painted: Vec<Px>,
    /// Step-back difference per cell.
    pub diff: Vec<f32>,
    /// Solid cells the screen response was learnt from.
    pub samples: usize,
}

fn luma(p: [f32; 3]) -> f32 {
    0.299 * p[0] + 0.587 * p[1] + 0.114 * p[2]
}

/// The shift (screen px) of `shot` against the preview drawn at screen size that
/// correlates best.
fn align(preview: &[Px], pw: usize, ph: usize, shot: &RgbImage) -> (i32, i32) {
    let (sw, sh) = (shot.width() as i32, shot.height() as i32);
    let (sx, sy) = (sw as f32 / pw as f32, sh as f32 / ph as f32);
    let want = |x: i32, y: i32| luma(preview[((y as f32 / sy) as usize).min(ph - 1) * pw + ((x as f32 / sx) as usize).min(pw - 1)]);
    let got = |x: i32, y: i32| luma(shot.get_pixel(x as u32, y as u32).0.map(f32::from));
    let mut best = (f64::MIN, (0, 0));
    for dy in -MAX_SHIFT..=MAX_SHIFT {
        for dx in -MAX_SHIFT..=MAX_SHIFT {
            let (mut n, mut sa, mut sb, mut saa, mut sbb, mut sab) = (0.0f64, 0.0, 0.0, 0.0, 0.0, 0.0);
            for y in (MAX_SHIFT..sh - MAX_SHIFT).step_by(2) {
                for x in (MAX_SHIFT..sw - MAX_SHIFT).step_by(2) {
                    let (a, b) = (want(x, y) as f64, got(x + dx, y + dy) as f64);
                    (n, sa, sb, saa, sbb, sab) = (n + 1.0, sa + a, sb + b, saa + a * a, sbb + b * b, sab + a * b);
                }
            }
            let cov = sab - sa * sb / n;
            let var = ((saa - sa * sa / n) * (sbb - sb * sb / n)).sqrt();
            let r = if var > 0.0 { cov / var } else { 0.0 };
            if r > best.0 {
                best = (r, (dx, dy));
            }
        }
    }
    best.1
}

/// Mean screen colour (0..1) of each plan cell, with the painting shifted back by `shift`.
fn cell_means(shot: &RgbImage, pw: usize, ph: usize, shift: (i32, i32)) -> Vec<[f32; 3]> {
    let (sw, sh) = (shot.width() as i32, shot.height() as i32);
    let (sx, sy) = (sw as f32 / pw as f32, sh as f32 / ph as f32);
    (0..pw * ph)
        .map(|i| {
            let (cx, cy) = ((i % pw) as f32, (i / pw) as f32);
            let (x0, x1) = ((cx * sx) as i32, (((cx + 1.0) * sx) as i32).max((cx * sx) as i32 + 1));
            let (y0, y1) = ((cy * sy) as i32, (((cy + 1.0) * sy) as i32).max((cy * sy) as i32 + 1));
            let (mut sum, mut n) = ([0.0f32; 3], 0.0f32);
            for y in y0..y1 {
                for x in x0..x1 {
                    let p = shot.get_pixel((x + shift.0).clamp(0, sw - 1) as u32, (y + shift.1).clamp(0, sh - 1) as u32).0;
                    (0..3).for_each(|k| sum[k] += p[k] as f32 / 255.0);
                    n += 1.0;
                }
            }
            sum.map(|v| v / n)
        })
        .collect()
}

/// Cells inside an area of one solid palette colour (all neighbours the same): what the
/// screen response is learnt from.
fn solid_samples(preview: &[Px], pw: usize, ph: usize, palette: &[Rgb], means: &[[f32; 3]]) -> Vec<Sample> {
    let exact = |p: Px| palette.iter().find(|c| (0..3).all(|k| (c[k] as f32 - p[k]).abs() < 0.5)).copied();
    let mut out = Vec::new();
    for y in 1..ph.saturating_sub(1) {
        for x in 1..pw.saturating_sub(1) {
            let i = y * pw + x;
            let Some(c) = exact(preview[i]) else { continue };
            let same = [i - 1, i + 1, i - pw, i + pw].iter().all(|&j| (0..3).all(|k| (preview[j][k] - preview[i][k]).abs() < 0.5));
            if same {
                out.push(Sample { hex: c, screen: means[i] });
            }
        }
    }
    out
}

/// Which kind of stroke last shaped each cell: 0 solid, 1 see-through, 2 texture.
fn kinds(plan: &Plan, dabs: &DabModel) -> Vec<u8> {
    let (w, h) = (plan.width, plan.height);
    let mut kind = vec![0u8; w * h];
    let mut mask = StrokeMask::new(w, h);
    for step in &plan.steps {
        let k = if TEXTURED.contains(&step.brush) { 2 } else { u8::from(!step.solid()) };
        if k == 0 {
            continue;
        }
        for s in &step.strokes {
            mask.paint(step, s, dabs);
            mask.touched.iter().for_each(|&i| kind[i] = kind[i].max(k));
            mask.clear();
        }
    }
    kind
}

/// Compares `shot` (the canvas as captured) with `preview` (the plan rendered by the
/// simulator, one pixel per plan cell).
pub fn verify(plan: &Plan, preview: &[Px], shot: &RgbImage, dabs: &DabModel) -> Verdict {
    let (pw, ph) = (plan.width, plan.height);
    let palette: Vec<Rgb> = plan.palette.iter().filter_map(|h| parse_hex(h).ok()).collect();
    let shift = align(preview, pw, ph, shot);
    let means = cell_means(shot, pw, ph, shift);
    let samples = solid_samples(preview, pw, ph, &palette, &means);
    let painted: Vec<Px> = if samples.len() >= MIN_SAMPLES {
        let r = Response::fit(&samples);
        means.iter().map(|&m| r.typed3(m).map(|v| v * 255.0)).collect()
    } else {
        means.iter().map(|m| m.map(|v| v * 255.0)).collect()
    };
    let blur = Blur::new(pw, ph, seen::SIGMA);
    let (bp, bq) = (blur.apply(&painted), blur.apply(preview));
    let diff: Vec<f32> = (0..pw * ph).map(|i| seen::pixel_error(dist(lab(bp[i]), lab(bq[i])), dist(lab(painted[i]), lab(preview[i])))).collect();
    let kind = kinds(plan, dabs);
    let parts = ["solid", "see-through", "texture"]
        .iter()
        .enumerate()
        .map(|(k, &name)| {
            let cells: Vec<usize> = (0..pw * ph).filter(|&i| kind[i] as usize == k).collect();
            let n = cells.len().max(1) as f32;
            let lightness = |p: Px| oklab(seen::to_u8(p))[0];
            Part {
                name,
                cells: cells.len(),
                error: cells.iter().map(|&i| diff[i]).sum::<f32>() / n,
                lighter: cells.iter().map(|&i| lightness(painted[i]) - lightness(preview[i])).sum::<f32>() / n,
            }
        })
        .collect();
    let error = diff.iter().sum::<f32>() / diff.len().max(1) as f32;
    Verdict { shift, error, parts, painted, diff, samples: samples.len() }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustpainter_core::planner::{BrushKind, Step};

    /// Two colours in bands, with a glaze over the middle.
    fn plan() -> Plan {
        let st = |color, opacity, brush, y: f32| Step { color, radius: 3.0, opacity, brush, strokes: vec![vec![[0.0, y], [59.0, y]]] };
        let mut steps: Vec<Step> = (0..40).step_by(6).map(|y| st(0, 1.0, BrushKind::Hard, y as f32)).collect();
        steps.extend((3..40).step_by(12).map(|y| st(1, 1.0, BrushKind::Hard, y as f32)));
        steps.push(st(1, 0.3, BrushKind::Hard, 20.0));
        Plan { width: 60, height: 40, palette: vec!["#1E3C64".into(), "#E6C878".into()], order: vec![0, 1], steps, unpainted_pixels: 0 }
    }

    /// The preview as the game would show it: 3 screen px per cell, shifted, through a
    /// brightening screen curve, optionally with the glaze twice as strong.
    fn shot(preview: &[Px], shift: (i32, i32), glaze_x2: Option<&Plan>) -> RgbImage {
        let (pw, ph) = (60, 40);
        let strong = glaze_x2.map(|p| {
            let mut q = p.clone();
            q.steps.last_mut().unwrap().opacity = 0.6;
            rustpainter_core::sim::render(&q, &[[30, 60, 100], [230, 200, 120]], &rustpainter_core::sim::base_canvas(pw, ph, Some([0, 0, 0])), &DabModel::default(), |_, _, _| {})
        });
        let src = strong.as_deref().unwrap_or(preview);
        RgbImage::from_fn(180, 120, |x, y| {
            let (cx, cy) = (((x as i32 - shift.0).clamp(0, 179) / 3) as usize, ((y as i32 - shift.1).clamp(0, 119) / 3) as usize);
            image::Rgb(src[cy * pw + cx].map(|v| (255.0 * (v / 255.0).powf(0.8) * 0.9 + 12.0).min(255.0) as u8))
        })
    }

    #[test]
    fn finds_the_shift_and_reads_colours_back() {
        let p = plan();
        let dabs = DabModel::default();
        let preview = rustpainter_core::sim::render(&p, &[[30, 60, 100], [230, 200, 120]], &rustpainter_core::sim::base_canvas(60, 40, Some([0, 0, 0])), &dabs, |_, _, _| {});
        let v = verify(&p, &preview, &shot(&preview, (2, -1), None), &dabs);
        assert_eq!(v.shift, (2, -1));
        assert!(v.samples >= MIN_SAMPLES && v.error < 0.02, "{} from {} samples", v.error, v.samples);
        // A glaze that came out twice as strong shows up in the see-through part, lighter.
        let v2 = verify(&p, &preview, &shot(&preview, (0, 0), Some(&p)), &dabs);
        let glaze = v2.parts.iter().find(|q| q.name == "see-through").unwrap();
        let solid = v2.parts.iter().find(|q| q.name == "solid").unwrap();
        assert!(glaze.error > 3.0 * solid.error && glaze.lighter > 0.02, "{:?}", v2.parts);
    }
}
