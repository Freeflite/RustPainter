// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! Animated plans: copy-or-fresh choices, colours shared across frames, and speed.

use super::pictures::*;
use crate::neon::estimate::Clock;
use crate::neon::frames::{copy_candidate, Ctx};
use crate::neon::pipeline::prepare;
use crate::neon::sim::wrong;
use crate::neon::*;
use image::RgbaImage;
use std::time::Instant;

const RED: [u8; 3] = [230, 30, 30];

#[test]
fn shifted_disc_matches_and_picks_the_cheaper_start() {
    let (a, b) = ((70.0, 80.0, 35.0), (76.0, 80.0, 35.0));
    let pics = [disc(160, 160, a, RED, Some([0, 0, 0])), disc(160, 160, b, RED, Some([0, 0, 0]))];
    let cfg = NeonCfg::default();
    let plan = plan(&pics, &BRUSHES, &cfg);
    let (outside, share) = against_disc(&plan, 1, b);
    assert!(outside <= 10 && share >= 0.95, "{outside} outside, {share} of the disc");
    assert!(!plan.frames[1].copy_previous || erases(&plan, 1), "copying must erase the old edge");

    // Rebuild both candidates for frame 2 and check the plan took the quicker one.
    let prep = prepare(&pics, &BRUSHES, &cfg);
    let t = default_timing();
    let cx = Ctx { w: prep.w, h: prep.h, palette: &prep.palette, brushes: &BRUSHES, t: &t };
    let mut clock = Clock::new(&t);
    clock.frame(0, false, &plan.frames[0].steps);
    let fresh = clock.clone().frame(1, false, &prep.fresh[1]);
    let copy = copy_candidate(&cx, &plan.frames[0].result, &prep.targets[1]);
    let copied = clock.clone().frame(1, true, &copy.steps);
    assert_eq!(plan.frames[1].copy_previous, copied < fresh, "copy {copied:.1} s vs fresh {fresh:.1} s");
    assert!(wrong(&prep.targets[1], &plan.frames[1].result, &prep.palette) <= 120);
}

#[test]
fn flicker_copies_then_goes_blank() {
    let on = disc(160, 160, (80.0, 80.0, 40.0), RED, Some([0, 0, 0]));
    let off = RgbaImage::from_pixel(160, 160, image::Rgba([0, 0, 0, 255]));
    let plan = plan(&[on.clone(), on, off], &BRUSHES, &NeonCfg::default());
    assert!(plan.frames[1].copy_previous && plan.frames[1].steps.is_empty());
    assert_eq!(plan.frames[1].result, plan.frames[0].result);
    assert!(!plan.frames[2].copy_previous && plan.frames[2].steps.is_empty());
    assert_eq!(lit(&plan, 2), 0);
    assert!(!erases(&plan, 0));
}

#[test]
fn adding_a_shape_copies_and_paints_only_the_new_part() {
    let a = disc(160, 160, (60.0, 80.0, 30.0), RED, Some([0, 0, 0]));
    let mut b = a.clone();
    rect(&mut b, (110, 40, 140, 120), [40, 220, 255]);
    let plan = plan(&[a, b], &BRUSHES, &NeonCfg::default());
    let f = &plan.frames[1];
    assert!(f.copy_previous && !erases(&plan, 1));
    assert!(f.steps.iter().all(|s| s.color != plan.frames[0].steps[0].color), "only the new colour is painted");
    assert_eq!(f.result[80 * 160 + 60], plan.frames[0].result[80 * 160 + 60]);
    assert!(f.result[80 * 160 + 125].is_some() && f.missed < 40, "missed {}", f.missed);
}

#[test]
fn colours_are_shared_between_frames() {
    let mut a = disc(160, 160, (60.0, 70.0, 30.0), [240, 20, 20], Some([0, 0, 0]));
    rect(&mut a, (100, 100, 140, 140), [30, 60, 240]);
    let mut b = disc(160, 160, (62.0, 70.0, 30.0), [226, 34, 28], Some([0, 0, 0]));
    rect(&mut b, (96, 96, 136, 136), [40, 70, 230]);
    let plan = plan(&[a, b], &BRUSHES, &NeonCfg::default());
    let at = |k: usize, x: usize, y: usize| plan.frames[k].result[y * plan.width + x];
    assert!(at(0, 60, 70).is_some());
    assert_eq!(at(0, 60, 70), at(1, 60, 70), "the disc keeps its colour");
    assert_eq!(at(0, 120, 120), at(1, 120, 120), "the square keeps its colour");
    let mut colours: Vec<[u8; 3]> = plan.frames.iter().flat_map(|f| f.result.iter().flatten().copied()).collect();
    colours.sort_unstable();
    colours.dedup();
    assert_eq!(colours.len(), 2, "{colours:?}");
}

/// A logo moving across a 240-cell sign over 5 frames.
fn moving_logo(k: u32) -> RgbaImage {
    let x = 70.0 + 20.0 * k as f32;
    let mut img = disc(240, 240, (x, 110.0, 45.0), [240, 200, 30], Some([0, 0, 0]));
    rect(&mut img, (40 + 10 * k, 170, 120 + 10 * k, 200), [40, 220, 255]);
    img
}

#[test]
#[cfg_attr(debug_assertions, ignore = "timing needs a release build")]
fn five_frames_on_240_cells_plan_quickly() {
    for (name, pics) in [
        ("filled", (0..5).map(moving_logo).collect::<Vec<_>>()),
        ("outline", (0..5).map(|k| noisy_gradient(240, 240, k + 1)).collect()),
    ] {
        let start = Instant::now();
        let plan = plan(&pics, &BRUSHES, &NeonCfg::default());
        let secs = start.elapsed().as_secs_f64();
        let paint = estimate(&plan, &default_timing());
        let copies: Vec<bool> = plan.frames.iter().map(|f| f.copy_previous).collect();
        eprintln!("{name}: {:?} planned in {secs:.2} s, paints in {paint:.0} s, copies {copies:?}", plan.style);
        assert_eq!(plan.frames.len(), 5);
        assert!(secs < 8.0, "{name} took {secs:.2} s");
    }
}
