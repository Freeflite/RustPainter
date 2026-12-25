// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! End-to-end checks of blend planning on a synthetic scene: a sky and a sea that are
//! smooth gradients, with a house in front, optionally with fine speckle all over.

use super::*;
use crate::estimate::estimate;
use crate::seen;
use crate::planner::Step;
use crate::profile::{ColorMode, PlannerCfg};
use crate::quantize::{quantize, Quantized};

const W: usize = 96;
const H: usize = 64;

fn brush(builds_up: bool) -> BrushCfg {
    BrushCfg {
        radii: vec![0.5, 0.8, 1.3, 2.0, 3.3, 5.2, 8.4, 13.4],
        opacity: 1.0,
        spacing: 0.25,
        size_scale: 1.0,
        size_offset: 0.0,
        min_size: 0.0,
        opacity_builds_up: builds_up,
    }
}

fn lerp(a: [u8; 3], b: [u8; 3], t: f32) -> image::Rgb<u8> {
    image::Rgb([0, 1, 2].map(|k| (a[k] as f32 + t * (b[k] as f32 - a[k] as f32)).round() as u8))
}

fn scene() -> (RgbImage, Quantized) {
    scene_with(0)
}

/// The sky, sea and house, plus `grain` levels of fine speckle (like fur or foliage).
fn scene_with(grain: i32) -> (RgbImage, Quantized) {
    let src = RgbImage::from_fn(W as u32, H as u32, |x, y| {
        let (x, y) = (x as usize, y as usize);
        let base = if (20..40).contains(&x) && (24..56).contains(&y) {
            if (27..33).contains(&x) && y >= 44 { image::Rgb([240, 235, 220]) } else { image::Rgb([190, 50, 35]) }
        } else if y < H / 2 {
            lerp([40, 90, 170], [175, 215, 240], y as f32 / (H / 2 - 1) as f32)
        } else {
            lerp([30, 90, 140], [10, 35, 80], (y - H / 2) as f32 / (H / 2 - 1) as f32)
        };
        let hash = ((x * 7919 + y * 104_729) ^ (x * y * 31)) % 97;
        let n = if hash < 30 { grain } else if hash > 66 { -grain } else { 0 };
        image::Rgb(base.0.map(|v| (v as i32 + n).clamp(0, 255) as u8))
    });
    let q = quantize(&src, ColorMode::Free, &[], 12, 1).unwrap();
    (src, q)
}

struct Run {
    plan: Plan,
    secs: f64,
    err: f32,
}

/// The scene is ~50 times smaller than a sign, so a minute buys ~50 times more mean
/// error: a stricter price than the default keeps the trade-off alike.
const RATE: f32 = 0.03;

fn strict() -> BlendCfg {
    BlendCfg { enabled: true, min_gain_per_min: RATE, ..BlendCfg::default() }
}

fn run(builds_up: bool, enabled: bool) -> (Run, Run, Canvas) {
    run_with(builds_up, &BlendCfg { enabled, ..strict() }, 0)
}

/// Blend and flat plans of the scene with `grain`, timed and measured from a step back.
fn run_with(builds_up: bool, bc: &BlendCfg, grain: i32) -> (Run, Run, Canvas) {
    let (src, q) = scene_with(grain);
    let start = vec![UNPAINTED; W * H];
    let cfg = PlannerCfg::default();
    let b = brush(builds_up);
    let inp = PlanInput { width: W, height: H, target: &q.index, palette: &q.palette, start: &start, radii: &b.radii, opacity: 1.0, spill: 0.0, cfg: &cfg, tip: Default::default() };
    let (plan, cv) = blend(&inp, &src, &b, bc);
    let flat = planner::plan(&inp);
    let dabs = DabModel::from(&b);
    let measure = |plan: Plan| {
        let px = sim::render(&plan, &q.palette, &start_canvas(&inp), &dabs, |_, _, _| {});
        Run { secs: estimate(&plan, &cost::default_timing()).0.seconds, err: seen::mean_error(&px, &src), plan }
    };
    let disabled = plan_with_blend(&inp, &src, &b, bc);
    if !bc.enabled {
        assert_eq!(format!("{disabled:?}"), format!("{flat:?}"));
    }
    (measure(plan), measure(flat), cv)
}

fn glazes(r: &Run) -> Vec<&Step> {
    r.plan.steps.iter().filter(|s| !s.solid()).collect()
}

#[test]
fn disabled_is_the_plain_planner() {
    run(false, false);
}

#[test]
fn fine_speckle_is_trimmed_for_time() {
    for builds_up in [false, true] {
        let at = |rate: f32, prune: bool| run_with(builds_up, &BlendCfg { min_gain_per_min: rate, prune, ..strict() }, 14).0;
        let flat = run_with(builds_up, &strict(), 14).1;
        let (all, light, hard) = (at(RATE / 4.0, false), at(RATE / 4.0, true), at(RATE, true));
        let msg = format!(
            "builds_up {builds_up}: flat {:.1}s {:.4}, unpruned {:.1}s {:.4}, light {:.1}s {:.4}, hard {:.1}s {:.4}",
            flat.secs, flat.err, all.secs, all.err, light.secs, light.err, hard.secs, hard.err
        );
        // Pruning saves time (some strokes even looked worse than what's under them);
        // a higher price trims harder.
        assert!(light.secs < all.secs && light.err < 1.1 * all.err, "{msg}");
        assert!(hard.secs < light.secs && hard.err > light.err, "{msg}");
        assert!(hard.secs < 0.7 * flat.secs, "{msg}");
    }
}

#[test]
fn glazes_cut_the_error_for_little_time() {
    for builds_up in [false, true] {
        for merge_colors in [false, true] {
            // Merged colours leave a lot for glazes to win back; a full palette less.
            let rate = if merge_colors { RATE } else { RATE / 4.0 };
            let bc = BlendCfg { merge_colors, min_gain_per_min: rate, ..strict() };
            let (blend, flat, _) = run_with(builds_up, &bc, 0);
            let msg = format!("builds_up {builds_up}, merge {merge_colors}: blend {:.1}s {:.4}, flat {:.1}s {:.4}", blend.secs, blend.err, flat.secs, flat.err);
            assert!(!glazes(&blend).is_empty(), "{msg}");
            if merge_colors {
                // Closer to the picture, and about as fast as flat on this small scene.
                assert!(blend.err < flat.err && blend.secs < 1.05 * flat.secs, "{msg}");
                // Fewer flat colours than the palette.
                let flat_colors: std::collections::BTreeSet<usize> = blend.plan.steps.iter().filter(|s| s.solid()).map(|s| s.color).collect();
                assert!(flat_colors.len() < blend.plan.palette.len(), "{flat_colors:?}");
            } else {
                assert!(blend.err < flat.err, "{msg}");
            }
            for s in glazes(&blend) {
                // Hard, medium or soft rows, palette colours, opacity as the painter types it.
                assert!(matches!(s.brush, BrushKind::Hard | BrushKind::Medium | BrushKind::Soft), "{:?}", s.brush);
                assert!(s.color < blend.plan.palette.len());
                let typed: f32 = format!("{:.2}", s.opacity).parse().unwrap();
                assert!(s.opacity >= 0.01 && typed == s.opacity, "{}", s.opacity);
            }
            // A cheaper rate buys more glazes and less error.
            let cheap = BlendCfg { min_gain_per_min: rate / 4.0, ..bc.clone() };
            let (more, _, _) = run_with(builds_up, &cheap, 0);
            assert!(more.err < blend.err && more.secs > blend.secs, "{msg}; cheaper {:.1}s {:.4}", more.secs, more.err);
        }
    }
}

#[test]
fn glazes_go_before_the_layers_in_front() {
    let bc = BlendCfg { prune: false, min_gain_per_min: RATE / 4.0, ..strict() };
    let (blend, flat, _) = run_with(false, &bc, 0);
    let steps = &blend.plan.steps;
    let first_glaze = steps.iter().position(|s| !s.solid()).unwrap();
    assert!(steps[first_glaze + 1..].iter().any(|s| s.solid()), "some flat layer follows a glaze");
    // Taking the glazes out leaves the base plan, in order.
    let flat_steps: Vec<&Step> = steps.iter().filter(|s| s.solid()).collect();
    assert_eq!(format!("{flat_steps:?}"), format!("{:?}", flat.plan.steps.iter().collect::<Vec<_>>()));
}

#[test]
fn texture_flecks_bring_back_trimmed_speckle() {
    let busyness = |px: Vec<Px>, src: &RgbImage| {
        let cv = Canvas::new(W, H, px, src);
        busy::Busy::new(&cv, (3.0 * seen::SIGMA).ceil() as usize).mean_error()
    };
    let (src, q) = scene_with(30);
    let dabs = DabModel::from(&brush(false));
    let render = |p: &Plan| sim::render(p, &q.palette, &sim::base_canvas(W, H, None), &dabs, |_, _, _| {});
    let without = run_with(false, &BlendCfg { texture: 0.0, ..strict() }, 30).0;
    let with = run_with(false, &BlendCfg { texture: 2.0, ..strict() }, 30).0;
    let textured: Vec<&Step> = with.plan.steps.iter().filter(|s| crate::brushes::TEXTURED.contains(&s.brush)).collect();
    assert!(!textured.is_empty(), "no texture steps");
    assert!(without.plan.steps.iter().all(|s| !crate::brushes::TEXTURED.contains(&s.brush)));
    for s in &textured {
        // Clicks of one brush, size and palette colour at full opacity.
        assert!(s.strokes.iter().all(|st| st.len() == 1) && s.opacity == 1.0 && s.color < q.palette.len(), "{s:?}");
    }
    let (b0, b1) = (busyness(render(&without.plan), &src), busyness(render(&with.plan), &src));
    assert!(b1 < b0, "texture error {b1} with flecks vs {b0} without");
    // The flecks cost a little step-back error at most.
    assert!(with.err < without.err * 1.1, "{} vs {}", with.err, without.err);
}

#[test]
fn planning_canvas_matches_the_renderer() {
    for builds_up in [false, true] {
        let (_, q) = scene();
        let (blend, _, cv) = run(builds_up, true);
        let px = sim::render(&blend.plan, &q.palette, &sim::base_canvas(W, H, None), &DabModel::from(&brush(builds_up)), |_, _, _| {});
        let worst = px.iter().zip(&cv.px).flat_map(|(a, b)| (0..3).map(move |k| (a[k] - b[k]).abs())).fold(0.0f32, f32::max);
        assert!(worst < 1e-3, "builds_up {builds_up}: off by {worst}");
    }
}
