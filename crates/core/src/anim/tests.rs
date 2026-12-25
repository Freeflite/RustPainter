// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! Tests for the presets, their keys and the frames drawn from them.

use super::keys::key_at;
use super::*;
use image::{Rgba, RgbaImage};

/// A transparent `w` x `h` picture with solid rectangles `(x0, y0, x1, y1, colour)`.
pub(super) fn pic(w: u32, h: u32, rects: &[(u32, u32, u32, u32, [u8; 3])]) -> RgbaImage {
    let mut img = RgbaImage::new(w, h);
    for &(x0, y0, x1, y1, [r, g, b]) in rects {
        for y in y0..y1 {
            for x in x0..x1 {
                img.put_pixel(x, y, Rgba([r, g, b, 255]));
            }
        }
    }
    img
}

/// Sum of alpha (0..1) over the columns `x0..x1` of `img`.
pub(super) fn ink(img: &RgbaImage, x0: u32, x1: u32) -> f32 {
    img.enumerate_pixels().filter(|(x, _, _)| (x0..x1).contains(x)).map(|(_, _, p)| p.0[3] as f32 / 255.0).sum()
}

fn lit_count(img: &RgbaImage) -> usize {
    img.pixels().filter(|p| p.0[3] >= 128).count()
}

fn logo() -> RgbaImage {
    pic(64, 48, &[(10, 8, 30, 40, [255, 40, 40]), (36, 20, 54, 30, [40, 255, 90])])
}

#[test]
fn every_preset_gives_n_frames_of_the_canvas_size() {
    for p in Preset::ALL {
        for n in [3, 5] {
            let f = frames(&logo(), p, n, 40, 30);
            assert_eq!(f.len(), n, "{}", p.name());
            assert!(f.iter().all(|i| i.dimensions() == (40, 30)), "{}", p.name());
            assert_eq!(keys(p, n).len(), n);
        }
    }
    assert!(frames(&logo(), Preset::Spin, 0, 40, 30).is_empty());
}

#[test]
fn every_preset_loops_back_to_frame_zero() {
    let wrapped = |v: f32| v.rem_euclid(1.0).min(1.0 - v.rem_euclid(1.0));
    let turned = |v: f32| v.rem_euclid(360.0).min(360.0 - v.rem_euclid(360.0));
    for p in Preset::ALL {
        for n in [3, 5] {
            let (a, b) = (key_at(p, 0, n), key_at(p, n, n));
            let same_move = if a.wrap { wrapped(a.dx - b.dx) < 1e-5 && wrapped(a.dy - b.dy) < 1e-5 } else { (a.dx - b.dx).abs() < 1e-5 && (a.dy - b.dy).abs() < 1e-5 };
            assert!(same_move, "{} offset {:?} vs {:?}", p.name(), a, b);
            assert!(turned(a.angle_deg - b.angle_deg) < 1e-3 && turned(a.hue_deg - b.hue_deg) < 1e-3, "{}", p.name());
            assert!((a.sx - b.sx).abs() < 1e-5 && (a.sy - b.sy).abs() < 1e-5 && a.visible == b.visible && a.reveal == b.reveal, "{}", p.name());
        }
    }
}

#[test]
fn still_frames_are_identical_and_flicker_goes_dark_last() {
    let f = frames(&logo(), Preset::Still, 5, 40, 30);
    assert!(f.windows(2).all(|w| w[0] == w[1]));
    assert!(lit_count(&f[0]) > 100);
    let fl = frames(&logo(), Preset::Flicker, 5, 40, 30);
    assert!(fl[4].pixels().all(|p| p.0 == [0, 0, 0, 0]));
    assert!(fl[..4].iter().all(|i| *i == f[0]));
}

#[test]
fn scroll_left_wraps_back_to_frame_zero() {
    let n = 5;
    assert!((key_at(Preset::ScrollLeft, n, n).dx + 1.0).abs() < 1e-6);
    let k0 = keys(Preset::ScrollLeft, n)[0];
    let full_lap = Key { dx: -1.0, ..k0 };
    let drawn = render_keys(&logo(), &[k0, full_lap], 40, 30);
    assert_eq!(drawn[0], drawn[1]);
    assert!(keys(Preset::ScrollLeft, n).windows(2).all(|w| w[1].dx < w[0].dx));
}

#[test]
fn scrolling_keeps_the_amount_of_light() {
    for p in [Preset::ScrollLeft, Preset::ScrollUp, Preset::ScrollDiagonal, Preset::ScrollRight] {
        let f = frames(&logo(), p, 3, 50, 37);
        let (a0, c0) = (ink(&f[0], 0, 50), lit_count(&f[0]) as f32);
        for img in &f[1..] {
            assert!((ink(img, 0, 50) - a0).abs() < 0.02 * a0, "{} ink", p.name());
            assert!((lit_count(img) as f32 - c0).abs() < 0.15 * c0, "{} lit pixels", p.name());
        }
    }
}

#[test]
fn flip_mirrors_the_middle_frames() {
    let left_blob = pic(100, 100, &[(10, 30, 40, 70, [255, 255, 255])]);
    let ks = keys(Preset::Flip, 5);
    assert!(ks[0].sx == 1.0 && ks[1].sx > 0.0 && ks[2].sx < 0.0 && ks[3].sx < 0.0 && ks[4].sx > 0.0);
    let f = frames(&left_blob, Preset::Flip, 5, 50, 50);
    let left = |i: &RgbaImage| ink(i, 0, 25);
    let right = |i: &RgbaImage| ink(i, 25, 50);
    assert!(left(&f[0]) > 0.0 && right(&f[0]) == 0.0);
    assert!(right(&f[2]) > 10.0 * left(&f[2]) && right(&f[3]) > 10.0 * left(&f[3]));
}

#[test]
fn typewriter_never_cuts_through_a_letter() {
    let two = pic(60, 20, &[(5, 5, 25, 15, [255, 255, 255]), (35, 5, 55, 15, [255, 255, 255])]);
    for (w, h) in [(60, 20), (90, 30), (40, 30)] {
        let f = frames(&two, Preset::Typewriter, 5, w, h);
        let (a_full, b_full) = (ink(&f[4], 0, w / 2), ink(&f[4], w / 2, w));
        assert!(a_full > 0.0 && b_full > 0.0);
        let mut last = 0.0;
        for img in &f {
            let (a, b) = (ink(img, 0, w / 2), ink(img, w / 2, w));
            assert!(a < 1e-3 || (a - a_full).abs() < 1e-3, "{w}x{h}: first letter cut ({a} of {a_full})");
            assert!(b < 1e-3 || (b - b_full).abs() < 1e-3, "{w}x{h}: second letter cut ({b} of {b_full})");
            assert!(a + b >= last - 1e-3, "{w}x{h}: reveal went backwards");
            last = a + b;
        }
        assert!(ink(&f[1], 0, w) > 0.0 && ink(&f[2], 0, w) < ink(&f[4], 0, w), "{w}x{h}: steps");
    }
}

#[test]
fn draw_on_wipes_in_from_the_left() {
    let f = frames(&logo(), Preset::DrawOn, 5, 64, 48);
    let lit: Vec<f32> = f.iter().map(|i| ink(i, 0, 64)).collect();
    assert!(lit.windows(2).all(|w| w[1] >= w[0]) && lit[0] > 0.0 && lit[0] < lit[4]);
    assert_eq!(f[4], frames(&logo(), Preset::Still, 1, 64, 48)[0]);
}

#[test]
fn spin_shrinks_the_picture_instead_of_cutting_corners() {
    let square = pic(40, 40, &[(0, 0, 40, 40, [255, 200, 0])]);
    let f = frames(&square, Preset::Spin, 5, 40, 40);
    let a0 = ink(&f[0], 0, 40);
    assert!(a0 < 0.6 * 1600.0, "frame 0 shrunk so its corners fit when turned");
    for img in &f[1..] {
        assert!((ink(img, 0, 40) - a0).abs() < 0.05 * a0, "no frame loses its corners");
    }
}

#[test]
fn edges_keep_their_colour_and_colour_cycle_keeps_alpha() {
    let red = pic(30, 30, &[(5, 5, 25, 25, [255, 0, 0])]);
    for p in [Preset::Pulse, Preset::Spin, Preset::GrowIn, Preset::ScrollDiagonal] {
        for img in frames(&red, p, 5, 37, 41) {
            assert!(img.pixels().filter(|q| q.0[3] > 0).all(|q| q.0[0] >= 250 && q.0[1] <= 5), "{} dark fringe", p.name());
        }
    }
    let f = frames(&red, Preset::ColourCycle, 3, 30, 30);
    assert_eq!(f[0].get_pixel(15, 15).0, [255, 0, 0, 255]);
    assert_eq!(f[1].get_pixel(15, 15).0, [0, 255, 0, 255]);
    assert_eq!(f[2].get_pixel(15, 15).0, [0, 0, 255, 255]);
    let alpha = |i: &RgbaImage| i.pixels().map(|q| q.0[3]).collect::<Vec<_>>();
    assert!(f.iter().all(|i| alpha(i) == alpha(&f[0])));
}

#[test]
#[ignore = "writes a strip of frames for every preset to look at"]
fn save_a_picture() {
    let (w, h, n) = (60u32, 40u32, 5usize);
    let mut sheet = RgbaImage::from_pixel(w * n as u32, h * Preset::ALL.len() as u32, Rgba([20, 20, 24, 255]));
    for (row, p) in Preset::ALL.into_iter().enumerate() {
        for (k, f) in frames(&logo(), p, n, w, h).iter().enumerate() {
            image::imageops::overlay(&mut sheet, f, (k as u32 * w) as i64, (row as u32 * h) as i64);
        }
    }
    sheet.save(std::env::temp_dir().join("rustpainter-anim.png")).unwrap();
}

#[test]
fn preset_values_names_and_costs() {
    let pulse: Vec<f32> = keys(Preset::Pulse, 5).iter().map(|k| k.sx).collect();
    assert!((pulse[0] - 1.0).abs() < 1e-5 && pulse[2] < 0.76 && pulse[2] > 0.72);
    let grow: Vec<f32> = keys(Preset::GrowIn, 5).iter().map(|k| k.sx).collect();
    assert_eq!(grow, vec![0.2, 0.4, 0.6, 0.8, 1.0]);
    assert!(keys(Preset::Bounce, 5).iter().all(|k| k.dy <= 0.0 && k.dy >= -0.12));
    assert_eq!(Preset::ScrollLeft.name(), "Scroll left");
    assert_eq!(Preset::ColourCycle.name(), "Colour cycle");
    let text: Vec<Preset> = Preset::ALL.into_iter().filter(|p| p.text_only()).collect();
    assert_eq!(text, vec![Preset::Typewriter, Preset::WordByWord]);
    assert_eq!(Preset::Flicker.relative_cost(5), 1.0);
    assert_eq!(Preset::Spin.relative_cost(5), 5.0);
    assert_eq!(Preset::ScrollUp.relative_cost(3), 3.0);
}
