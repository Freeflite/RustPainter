// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! End-to-end checks of glow planning on a synthetic neon line.

use super::*;
use crate::color::Rgb;
use crate::estimate::estimate;
use crate::planner::{Plan, UNPAINTED};
use crate::profile::{PlannerCfg, TimingCfg};
use crate::sim::{self, DabModel};

const BG: Rgb = [0, 0, 0];
const LINE: Rgb = [176, 222, 35];
const HALO: Rgb = [50, 62, 10];

fn brush(builds_up: bool) -> BrushCfg {
    BrushCfg {
        radii: vec![0.5, 1.3, 2.0, 3.3, 5.2, 8.4],
        opacity: 1.0,
        spacing: 0.25,
        size_scale: 1.0,
        size_offset: 0.0,
        min_size: 0.0,
        opacity_builds_up: builds_up,
    }
}

/// A 2 px bright line with a glow fading over ~8 px, its quantized target, and a short
/// dim streak far from the line.
fn neon(w: usize, h: usize) -> (RgbImage, Vec<u16>) {
    let mut src = RgbImage::new(w as u32, h as u32);
    let mut target = vec![0u16; w * h];
    for (i, t) in target.iter_mut().enumerate() {
        let (x, y) = ((i % w) as f32, (i / w) as f32);
        let dx = (10.0 - x).max(x - 53.0).max(0.0);
        let dy = (y - 24.5).abs() - 0.5;
        let d = (dx * dx + dy.max(0.0).powi(2)).sqrt();
        let a = if d <= 0.0 { 1.0 } else { 0.45 * (-d / 3.0).exp() };
        let mut c = [0, 1, 2].map(|k| (BG[k] as f32 + a * (LINE[k] as f32 - BG[k] as f32)).round() as u8);
        *t = if d <= 0.0 { 1 } else if a > 0.2 { 2 } else { 0 };
        if y == 6.0 && (20.0..30.0).contains(&x) {
            (c, *t) = (HALO, 2);
        }
        src.put_pixel(x as u32, y as u32, image::Rgb(c));
    }
    (src, target)
}

fn plans(builds_up: bool, enabled: bool) -> (Plan, Plan, RgbImage, Vec<Rgb>) {
    let (w, h) = (64, 48);
    let (src, target) = neon(w, h);
    let palette = vec![BG, LINE, HALO];
    let start = vec![UNPAINTED; w * h];
    let cfg = PlannerCfg::default();
    let inp = PlanInput { width: w, height: h, target: &target, palette: &palette, start: &start, radii: &brush(true).radii, opacity: 1.0, spill: 0.0, cfg: &cfg, tip: Default::default() };
    let glow = plan_with_glow(&inp, &src, &brush(builds_up), &GlowCfg { enabled, ..GlowCfg::default() });
    (glow, planner::plan(&inp), src, palette)
}

#[test]
fn disabled_is_the_plain_planner() {
    let (glow, flat, _, _) = plans(true, false);
    assert_eq!(format!("{glow:?}"), format!("{flat:?}"));
}

#[test]
fn soft_steps_follow_the_background_and_the_halo_goes_soft() {
    for builds_up in [true, false] {
        let (glow, _, src, palette) = plans(builds_up, true);
        let kinds: Vec<(usize, BrushKind)> = glow.steps.iter().map(|s| (s.color, s.brush)).collect();
        let first_soft = kinds.iter().position(|k| k.1 == HALO_BRUSH).expect("soft steps");
        let last_soft = kinds.iter().rposition(|k| k.1 == HALO_BRUSH).unwrap();
        assert!(kinds[..first_soft].iter().all(|&k| k == (0, BrushKind::Hard)), "{kinds:?}");
        assert!(kinds[first_soft..=last_soft].iter().all(|k| k.1 == HALO_BRUSH), "{kinds:?}");
        assert!(kinds[last_soft + 1..].iter().all(|k| k.1 == BrushKind::Hard && k.0 != 0), "{kinds:?}");
        assert!(kinds.contains(&(1, HALO_BRUSH)), "the line colour glows: {kinds:?}");
        // The dim streak stays a crisp line; the halo band doesn't.
        assert!(kinds.contains(&(2, BrushKind::Hard)), "{kinds:?}");
        for s in glow.steps.iter().filter(|s| s.color == 2 && s.brush == BrushKind::Hard) {
            assert!(s.strokes.iter().flatten().all(|p| p[1] < 9.0), "halo painted flat: {:?}", s.strokes);
        }
        // Soft opacities are exactly what the painter types: two decimals, at least 0.01.
        for s in glow.steps.iter().filter(|s| s.brush == HALO_BRUSH) {
            let typed: f32 = format!("{:.2}", s.opacity).parse().unwrap();
            assert!(s.opacity >= 0.01 && s.opacity <= 1.0 && typed == s.opacity, "{}", s.opacity);
        }
        // Closer to the source than the same plan without its soft steps.
        let dabs = DabModel::from(&brush(builds_up));
        let base = sim::base_canvas(64, 48, None);
        let mut bare = glow.clone();
        bare.steps.retain(|s| s.brush == BrushKind::Hard);
        let err = |p: &Plan| sim::mean_error(&sim::render(p, &palette, &base, &dabs, |_, _, _| {}), &src);
        assert!(err(&glow) < 0.8 * err(&bare), "glow {} vs bare {}", err(&glow), err(&bare));
    }
}

#[test]
fn estimate_counts_the_brush_type_changes() {
    let (glow, _, _, _) = plans(true, true);
    let t = TimingCfg { travel_ms: 12.0, down_ms: 12.0, up_ms: 12.0, vertex_ms: 45.0, max_segment_px: 0.0, color_switch: 0.6, brush_switch: 0.58, kind_switch: 0.15, opacity_switch: 0.58 };
    let (e, _) = estimate(&glow, &t);
    assert_eq!(e.kind_switches, 2);
}

#[test]
fn opacities_are_typed_with_two_decimals() {
    assert_eq!(typed_opacity(0.004), 0.01);
    assert_eq!(typed_opacity(0.126), 0.13);
    assert_eq!(typed_opacity(0.3), "0.30".parse::<f32>().unwrap());
    assert_eq!(format!("{:.2}", typed_opacity(0.07)).parse::<f32>().unwrap(), typed_opacity(0.07));
}

#[test]
fn coverage_reads_glow_strength() {
    assert!((halo::coverage([53, 67, 11], LINE, BG) - 0.3).abs() < 0.01);
    assert_eq!(halo::coverage(BG, LINE, BG), 0.0);
    assert_eq!(halo::coverage([255, 255, 255], LINE, BG), 1.0);
}

#[test]
fn fit_recovers_a_known_glow() {
    for builds_up in [true, false] {
        let dabs = DabModel { builds_up, ..DabModel::default() };
        let x: Vec<f32> = (0..12).map(|d| d as f32 + 1.0).collect();
        let alpha = x.iter().map(|&x| fit::cross_section(6.0, 0.1, x, &dabs)).collect();
        let want = fit::Want { x, alpha, weight: vec![1.0; 12] };
        let passes = fit::fit(&[want], (1.0, 8.0), 1, 0.3, &dabs);
        assert_eq!(passes, vec![fit::Pass { radius: 6.0, opacity: vec![0.1] }]);
    }
    // Capped: about the soft brush's strength (averaged over where the dabs fall); built
    // up: several times more.
    let k = HALO_BRUSH.model().strength(0.1);
    let capped = DabModel { builds_up: false, ..DabModel::default() };
    assert!((fit::cross_section(6.0, 0.1, 0.0, &capped) - k).abs() < 0.02 * k.max(0.1));
    assert!(fit::cross_section(6.0, 0.1, 0.0, &DabModel::default()) > 3.0 * k);
}
