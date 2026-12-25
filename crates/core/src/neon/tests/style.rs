// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! The Auto style and colour handling: photos become outlines, flat logos fills, and
//! anti-aliased edges don't turn into extra colours.

use super::pictures::*;
use crate::neon::*;
use image::{Rgba, RgbaImage};

#[test]
fn photo_like_noisy_gradient_is_outline() {
    let plan = plan(&[noisy_gradient(160, 160, 7)], &BRUSHES, &NeonCfg::default());
    assert_eq!(plan.style, NeonStyle::Outline);
    assert!(lit(&plan, 0) > 0);
    assert!(plan.frames[0].steps.iter().all(|s| s.size <= 1 && s.tool == NeonTool::Brush));
}

/// A red disc on white, drawn 4x larger with smooth (anti-aliased) edges, then fitted.
fn smooth_logo() -> RgbaImage {
    let (n, r) = (640u32, 200.0f32);
    let big = RgbaImage::from_fn(n, n, |x, y| {
        let mut cover = 0.0;
        for k in 0..16 {
            let (sx, sy) = (x as f32 + (k % 4) as f32 / 4.0, y as f32 + (k / 4) as f32 / 4.0);
            cover += f32::from(in_disc_f(sx, sy, 320.0, 320.0, r)) / 16.0;
        }
        let mix = |a: f32, b: f32| (a * cover + b * (1.0 - cover)).round() as u8;
        Rgba([mix(220.0, 255.0), mix(20.0, 255.0), mix(40.0, 255.0), 255])
    });
    fit(&big, 160, 160, 1.0)
}

fn in_disc_f(x: f32, y: f32, cx: f32, cy: f32, r: f32) -> bool {
    (x - cx).powi(2) + (y - cy).powi(2) <= r * r
}

#[test]
fn smooth_logo_on_white_is_one_filled_colour() {
    let plan = plan(&[smooth_logo()], &BRUSHES, &NeonCfg::default());
    assert_eq!(plan.style, NeonStyle::Filled);
    let mut colours: Vec<[u8; 3]> = plan.frames[0].result.iter().flatten().copied().collect();
    colours.sort_unstable();
    colours.dedup();
    assert_eq!(colours.len(), 1, "{colours:?}");
    // The edge cells are part red: allow half a cell either way.
    let (outside, _) = against_disc(&plan, 0, (79.5, 79.5, 50.5));
    let (_, share) = against_disc(&plan, 0, (79.5, 79.5, 49.5));
    assert!(outside == 0 && share >= 0.95, "{outside} outside, {share} lit");
}

#[test]
fn without_boost_dark_colours_stay_off_and_colours_are_kept() {
    let mut img = disc(120, 120, (40.0, 60.0, 25.0), [200, 120, 60], Some([0, 0, 0]));
    rect(&mut img, (75, 40, 110, 80), [60, 20, 20]);
    let cfg = NeonCfg { boost: false, ..NeonCfg::default() };
    let plan = plan(&[img], &BRUSHES, &cfg);
    let res = &plan.frames[0].result;
    assert_eq!(res[60 * 120 + 40], Some([200, 120, 60]));
    assert!(res[60 * 120 + 92].is_none(), "the dark square is off");
}

#[test]
fn boost_makes_colours_bright_and_greys_white() {
    let mut img = disc(120, 120, (40.0, 60.0, 25.0), [150, 90, 60], Some([0, 0, 0]));
    rect(&mut img, (75, 40, 110, 80), [140, 140, 140]);
    let plan = plan(&[img], &BRUSHES, &NeonCfg::default());
    let res = &plan.frames[0].result;
    let warm = res[60 * 120 + 40].unwrap();
    assert_eq!(warm[0], 255);
    assert!(warm[2] < 60, "{warm:?}");
    assert_eq!(res[60 * 120 + 92], Some([255, 255, 255]));
}
