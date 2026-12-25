// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! Fitting, which cells light, single-frame plans, estimates and previews.

use super::pictures::*;
use crate::neon::*;
use image::{Rgba, RgbaImage};

const DISC: (f32, f32, f32) = (80.0, 80.0, 40.0);

#[test]
fn fit_letterboxes_a_wide_picture() {
    let img = RgbaImage::from_pixel(100, 50, Rgba([255, 0, 0, 255]));
    let f = fit(&img, 60, 60, 1.0);
    assert_eq!(f.dimensions(), (60, 60));
    for y in 0..60 {
        let a = f.get_pixel(30, y)[3];
        assert_eq!(a, if (15..45).contains(&y) { 255 } else { 0 }, "row {y}");
    }
    assert_eq!(f.get_pixel(0, 30).0, [255, 0, 0, 255]);
}

#[test]
fn fit_squashes_onto_stretched_cells() {
    // A square sign whose cells are twice as tall as wide: a square picture fills it.
    let img = RgbaImage::from_pixel(50, 50, Rgba([0, 255, 0, 255]));
    let f = fit(&img, 60, 30, 1.0);
    assert!(f.pixels().all(|p| p.0 == [0, 255, 0, 255]));
    // A tall picture on a 2:1 sign covers a quarter of the width, centred.
    let tall = RgbaImage::from_pixel(50, 100, Rgba([0, 0, 255, 255]));
    let f = fit(&tall, 80, 40, 2.0);
    let opaque: Vec<u32> = (0..80).filter(|&x| f.get_pixel(x, 20)[3] == 255).collect();
    assert_eq!((opaque[0], opaque.len()), (30, 20));
}

fn check_red_disc(img: &RgbaImage) {
    let plan = plan(std::slice::from_ref(img), &BRUSHES, &NeonCfg::default());
    assert_eq!(plan.style, NeonStyle::Filled);
    let (outside, share) = against_disc(&plan, 0, DISC);
    assert_eq!(outside, 0, "lit outside the disc");
    assert!(share >= 0.95, "only {share} of the disc lit");
    assert!(!erases(&plan, 0), "a fresh frame never erases");
    assert!(plan.frames[0].result.iter().flatten().all(|c| c[0] > 200 && c[1] < 60 && c[2] < 60));
}

#[test]
fn red_disc_on_black_is_filled() {
    check_red_disc(&disc(160, 160, DISC, [230, 30, 30], Some([0, 0, 0])));
}

#[test]
fn red_disc_on_transparent_is_filled() {
    check_red_disc(&disc(160, 160, DISC, [230, 30, 30], None));
}

#[test]
fn red_disc_on_a_light_border_colour_is_filled() {
    check_red_disc(&disc(160, 160, DISC, [230, 30, 30], Some([235, 240, 225])));
}

#[test]
fn dark_background_is_off() {
    // A dark, uneven backdrop (no single border colour) around a green square.
    let mut img = RgbaImage::from_fn(120, 120, |x, y| {
        let v = if (x / 2 + y / 3) % 2 == 0 { 16 } else { 34 };
        Rgba([v, v + 2, v, 255])
    });
    rect(&mut img, (30, 30, 90, 90), [40, 230, 70]);
    let plan = plan(&[img], &BRUSHES, &NeonCfg::default());
    let w = plan.width;
    let res = &plan.frames[0].result;
    let square = |i: usize| (30..90).contains(&(i % w)) && (30..90).contains(&(i / w));
    assert!(res.iter().enumerate().all(|(i, c)| c.is_none() || square(i)), "lit outside the square");
    assert!(res.iter().enumerate().filter(|&(i, c)| square(i) && c.is_some()).count() >= 3420);
}

#[test]
fn outline_traces_the_rim() {
    let img = disc(160, 160, DISC, [230, 30, 30], Some([0, 0, 0]));
    let cfg = NeonCfg { style: NeonStyle::Outline, ..NeonCfg::default() };
    let plan = plan(&[img], &BRUSHES, &cfg);
    assert_eq!(plan.style, NeonStyle::Outline);
    let (outside, _) = against_disc(&plan, 0, DISC);
    assert_eq!(outside, 0);
    let res = &plan.frames[0].result;
    assert!(res[80 * 160 + 80].is_none(), "the middle stays dark");
    assert!(res[42 * 160 + 80].is_some() && res[80 * 160 + 118].is_some(), "the rim is lit");
    assert!(plan.frames[0].steps.iter().all(|s| s.size <= 1 && s.tool == NeonTool::Brush));
    assert_eq!(plan.frames[0].missed, 0);
}

#[test]
fn estimate_is_positive_and_grows_with_strokes() {
    let t = default_timing();
    let mut plan = plan(&[disc(160, 160, DISC, [230, 30, 30], None)], &BRUSHES, &NeonCfg::default());
    let before = estimate(&plan, &t);
    assert!(before > 0.0);
    plan.frames[0].steps[0].strokes.push(vec![[1.0, 1.0], [50.0, 1.0], [50.0, 9.0]]);
    assert!(estimate(&plan, &t) > before);
}

#[test]
fn preview_has_the_right_size_and_glows() {
    let plan = plan(&[disc(160, 160, DISC, [230, 30, 30], None)], &BRUSHES, &NeonCfg::default());
    let img = preview(&plan, 0, 1.25, 3);
    assert_eq!(img.dimensions(), (480, 600));
    let mid = img.get_pixel(240, 300).0;
    assert!(mid[0] > 200 && mid[1] < 120, "{mid:?}");
    let corner = img.get_pixel(2, 2).0;
    assert!(corner.iter().zip([40, 44, 44]).all(|(&a, b)| a.abs_diff(b) <= 3), "{corner:?}");
    // In the dark cell just above the disc, the glow lifts the backdrop's red.
    let top = (0..160).find(|&y| plan.frames[0].result[y * 160 + 80].is_some()).unwrap();
    let near = img.get_pixel(241, ((top as f32 - 0.5) * 3.75) as u32).0;
    assert!(near[0] > 60, "{near:?}");
    assert_eq!(preview(&plan, 7, 1.0, 2).dimensions(), (320, 320));
}
