// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! The readable report (report.txt): one section per thing the sheets measure.

use super::Model;
use crate::deepcal::spec::ALL_BRUSHES;
use rustpainter_core::color::to_hex;
use std::fmt::Write;

pub fn text(m: &Model) -> String {
    let mut o = String::new();
    let names: Vec<String> = m.sheets.iter().map(|(i, n)| format!("{i} {n}")).collect();
    let _ = writeln!(o, "Deep calibration analysis of {} sheets: {}.\n", m.sheets.len(), names.join(", "));
    screen(&mut o, m);
    blends(&mut o, m);
    footprints(&mut o, m);
    passes(&mut o, m);
    strokes(&mut o, m);
    check(&mut o, m);
    timing(&mut o, m);
    o
}

fn screen(o: &mut String, m: &Model) {
    let s = &m.screen;
    let _ = writeln!(o, "SCREEN COLOURS");
    let _ = writeln!(o, "  Learnt from {} solid patches; the curves explain them within {:.1} steps of 255 on average ({:.1} for 95%).", s.samples, s.fit_miss[0], s.fit_miss[1]);
    for (h, v) in &s.shows {
        let _ = writeln!(o, "  typed {} shows as {}", to_hex(*h), to_hex(*v));
    }
    for (c, name) in ["red", "green", "blue"].iter().enumerate() {
        if let Some(v) = s.clips_from[c] {
            let _ = writeln!(o, "  {name} stops getting brighter on screen from typed {v}: brighter values can't be told apart");
        }
    }
    if let Some(b) = s.black_spread {
        let _ = writeln!(o, "  Black varies by {b:.1} steps across the canvas (lighting).");
    }
    if let Some(w) = s.white_spread {
        let _ = writeln!(o, "  White varies by {w:.1} steps across the canvas.");
    }
    let _ = writeln!(o, "  Marks land {:+.1}, {:+.1} px from the clicked point.\n", m.mark_offset[0], m.mark_offset[1]);
}

fn blends(o: &mut String, m: &Model) {
    let b = &m.blends;
    if b.rows.is_empty() {
        return;
    }
    let _ = writeln!(o, "HOW COLOURS MIX (hard brush, 6 inks over 12 bases)");
    let _ = writeln!(o, "  opacity  tests  | typed: coverage  miss | linear: coverage  miss");
    for r in &b.rows {
        let _ = writeln!(o, "  {:7.2}  {:5}  |        {:8.3}  {:4.1} |         {:8.3}  {:4.1}", r.opacity, r.tests, r.alpha[0], r.miss[0], r.alpha[1], r.miss[1]);
    }
    let _ = writeln!(o, "  The game mixes {} (misses are the worst channel, in steps of 255).", b.space.name());
    for (u, c, op, miss) in &b.worst {
        let _ = writeln!(o, "    worst: {} over {} at {op:.2}: off by {miss:.1}", to_hex(*c), to_hex(*u));
    }
    let _ = writeln!(o);
}

fn footprints(o: &mut String, m: &Model) {
    if m.footprints.is_empty() {
        return;
    }
    let _ = writeln!(o, "FOOTPRINTS (one click, full strength; radii relative to what the size mapping expects)");
    let _ = writeln!(o, "  brush      colour   r px   size | edge  falloff  peak | half-cover  area  glow  repeat");
    for f in &m.footprints {
        let rep = f.repeat.map_or("    -".to_string(), |r| format!("{r:5.2}"));
        let _ = writeln!(
            o,
            "  {:<9}  {}  {:5.0}  {:5.2} | {:4.2}  {:7.2}  {:4.2} | {:10.2}  {:4.2}  {:4.2}  {rep}",
            format!("{:?}", f.brush),
            to_hex(f.color),
            f.radius_px,
            f.size,
            f.r_ratio,
            f.falloff,
            f.peak,
            f.half_ratio,
            f.area_ratio,
            f.halo
        );
    }
    let _ = writeln!(o, "  edge, falloff, peak: the fitted shape, coverage = peak * (1 - (d/edge)^2)^falloff (falloff 0 is a flat disc).");
    let _ = writeln!(o, "  half-cover: where coverage falls to half. area: all coverage / the expected disc. glow: coverage just outside the edge.");
    let _ = writeln!(o, "  repeat: 0 means every click leaves the same stamp; 0.3 and up means it's random each time.");
    let _ = writeln!(o, "  footprints.png shows them: rows Soft, Medium, Hard, Square, Rough, SplatterA, SplatterB; columns small to large.\n");
}

fn passes(o: &mut String, m: &Model) {
    if m.passes.is_empty() {
        return;
    }
    let _ = writeln!(o, "OPACITY AND PASSES (coverage in the middle of the mark)");
    for b in ALL_BRUSHES {
        for p in m.passes.iter().filter(|p| p.brush == b) {
            let _ = writeln!(o, "  {:?}, {}: opacity -> coverage after 1..5 passes", p.brush, p.kind);
            for (op, a) in p.opacities.iter().zip(&p.alpha) {
                let cells: Vec<String> = a.iter().map(|v| v.map_or("    -".to_string(), |v| format!("{v:5.2}"))).collect();
                let _ = writeln!(o, "    {op:4.2}: {}", cells.join(" "));
            }
            if let (Some(s), Some(n)) = (p.stack_miss, p.same_miss) {
                let verdict = if s <= n { "repeats build up like 1 - (1 - a)^n" } else { "repeats add little" };
                let _ = writeln!(o, "    {verdict} (miss {s:.3} for build-up, {n:.3} for none)");
            }
        }
    }
    let _ = writeln!(o);
}

fn strokes(o: &mut String, m: &Model) {
    if m.strokes.is_empty() {
        return;
    }
    let _ = writeln!(o, "TEXTURED DRAGS (one drag along a line, full strength)");
    let _ = writeln!(o, "  brush      spacing  r px | core  width  unbroken");
    for s in &m.strokes {
        let _ = writeln!(o, "  {:<9}  {:7.2}  {:4.0} | {:4.2}  {:5.2}  {:8.2}", format!("{:?}", s.brush), s.spacing, s.radius_px, s.core, s.width_ratio, s.unbroken);
    }
    let _ = writeln!(o, "  core: coverage within half a radius of the line. width: real width / expected. unbroken: share of the line at least half covered.\n");
}

fn check(o: &mut String, m: &Model) {
    let Some(c) = &m.check else { return };
    let _ = writeln!(o, "CHECK ({} random marks)", c.tests);
    let _ = writeln!(o, "  Predicted from these measurements: colours off by {:.1} steps on average (coverage off by {:.3}).", c.color_miss[0], c.alpha_miss[0]);
    let _ = writeln!(o, "  With the planner's built-in brushes: {:.1} steps ({:.3}).", c.color_miss[1], c.alpha_miss[1]);
    for r in &c.worst {
        let _ = writeln!(o, "    worst: test {} {:?} {} x{} at {:.2}: seen {:.2}, predicted {:.2}", r.id, r.brush, r.kind, r.passes, r.opacity, r.seen, r.fitted);
    }
    let _ = writeln!(o);
}

fn timing(o: &mut String, m: &Model) {
    if m.timing.is_empty() {
        return;
    }
    let _ = writeln!(o, "WHAT EACH MOVE TOOK (seconds)");
    for t in &m.timing {
        let _ = writeln!(o, "  {:<18} {:5} times  median {:5.2}  mean {:5.2}", t.what, t.count, t.median_s, t.mean_s);
    }
}
