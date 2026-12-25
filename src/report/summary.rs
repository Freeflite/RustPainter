// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! The plan summary: per-layer table, totals, time estimate and the dot-matrix baseline.

use super::{fmt_dur, Fidelity};
use crate::pipeline::{Planned, ProfileSource};
use rustpainter_core::brushes;
use rustpainter_core::estimate;
use rustpainter_core::planner::Plan;
use rustpainter_core::profile::Profile;
use std::fmt::Write as _;
use std::path::Path;

pub struct SummaryInput<'a> {
    pub image: &'a Path,
    pub prof: &'a Profile,
    pub source: &'a ProfileSource,
    pub planned: &'a Planned,
    pub fidelity: &'a Fidelity,
    pub spill: f32,
    pub out: &'a Path,
}

/// Returns the summary text and the estimated paint time in seconds.
pub fn summary(s: &SummaryInput) -> (String, f64) {
    let (p, prof) = (s.planned, s.prof);
    let (w, h) = (p.plan.width, p.plan.height);
    let (est, layers) = estimate::estimate(&p.plan, &prof.timing);
    let r_min = prof.brush.radii.iter().copied().fold(f32::MAX, f32::min);
    let base = estimate::baseline_rows(&p.q.index, &p.start, w, h, p.q.palette.len(), r_min, &prof.timing);

    let mut out = String::new();
    macro_rules! say { ($($t:tt)*) => { writeln!(out, $($t)*).unwrap() } }
    say!("RustPainter plan for {}", s.image.display());
    say!("Profile: {}", prof.name);
    say!("Canvas {w}x{h}, {} colors, brush radii {:?}", p.q.palette.len(), prof.brush.radii);
    say!("");
    say!("Layers, painted back to front:");
    say!("  #   color     target px  strokes  brush radii               est. time");
    for (i, l) in layers.iter().enumerate() {
        let radii: Vec<String> = l.radii.iter().map(|r| format!("{r}")).collect();
        say!(
            "  {:<3} {}  {:>9}  {:>7}  {:<24}  {:>9}",
            i + 1,
            p.plan.palette[l.color],
            p.q.count(l.color),
            l.strokes,
            radii.join(","),
            fmt_dur(l.seconds)
        );
    }
    say!("");
    say!(
        "Total: {} strokes, {} corners, {:.0} px of brush travel, {} color changes, {} brush-size changes, \
         {} brush-type changes, {} opacity changes",
        est.strokes,
        est.vertices,
        est.brush_px,
        est.color_switches,
        est.brush_switches,
        est.kind_switches,
        est.opacity_switches
    );
    say!("Brushes: {}", brush_use(&p.plan));
    say!("Estimated paint time: {}  (strokes {}, UI changes {})", fmt_dur(est.seconds), fmt_dur(est.stroke_s), fmt_dur(est.switch_s));
    say!(
        "Dot-matrix baseline (radius {r_min}, row by row, same colors, no dithering): {} strokes, {}",
        base.strokes,
        fmt_dur(base.seconds)
    );
    if est.seconds > 0.0 {
        say!("Speedup vs. baseline: {:.1}x", base.seconds / est.seconds);
    }
    let spill = if s.spill > 0.0 { format!(", spill tolerance {}", s.spill) } else { String::new() };
    if prof.glow.enabled || prof.blend.enabled {
        say!("Simulated result: translucent strokes blend colours, so it's judged against the source image instead of the flat target");
    } else {
        say!(
            "Simulated result: {:.2}% of pixels match the target ({} unpainted{spill})",
            100.0 * s.fidelity.matched,
            p.plan.unpainted_pixels
        );
    }
    say!("Looks different from the source by {:.4} (seen from a step back, Oklab, lower is closer)", s.fidelity.error);
    say!("Planning took {:.1}s", p.secs);
    say!("");
    if *s.source == ProfileSource::Builtin {
        say!("Times use the uncalibrated timing in the profile: trust the ratio, not the clock.");
    }
    say!("Outputs in {}: compare.png, preview.png, target.png, diff.png, layers/, plan.json", s.out.display());
    (out, est.seconds)
}

/// Strokes per brush and what they do, e.g. "hard 9870 (flat), medium 412 (see-through)".
fn brush_use(plan: &Plan) -> String {
    let mut parts = Vec::new();
    for kind in brushes::ALL {
        let steps = plan.steps.iter().filter(|s| s.brush == kind);
        let (solid, other): (Vec<_>, Vec<_>) = steps.partition(|s| s.solid());
        let count = |v: &[&rustpainter_core::planner::Step]| v.iter().map(|s| s.strokes.len()).sum::<usize>();
        let job = if brushes::TEXTURED.contains(&kind) { "texture" } else { "see-through" };
        for (n, what) in [(count(&solid), "flat"), (count(&other), job)] {
            if n > 0 {
                parts.push(format!("{} {n} ({what})", kind.name()));
            }
        }
    }
    if parts.is_empty() { "none".into() } else { parts.join(", ") }
}
