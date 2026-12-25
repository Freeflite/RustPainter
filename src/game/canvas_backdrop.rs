// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! Edges of a sign that stands clear against the editor's plain backdrop, such as a
//! banner or the town sign post's plate. Matching the canvas colour (`canvas_detect`)
//! cuts these short: a banner's cloth shades from orange to grey and has ragged ends,
//! and the plate's edge has a lighter bevel that still takes paint. Here each line walks
//! in from the box edge across the backdrop to the first thing that isn't backdrop.
//!
//! A picture frame also stands on the backdrop, but its canvas sits inside a band of
//! frame; `canvas_detect` tells the two apart.

use super::rect::ScreenRect;
use image::RgbImage;
use std::collections::HashMap;

const TOLERANCE: i32 = 16;
/// Non-backdrop pixels in a row that make an edge (one stray pixel doesn't).
const RUN: i32 = 3;
/// Walk lines per side, spread evenly along it.
const LINES: i32 = 17;
/// Lines that must start on the backdrop for a side to count.
const MIN_LINES: usize = 5;
/// The backdrop's colour must cover this share of the screen left of the controls.
const MIN_SHARE: f32 = 0.25;
/// The controls panel takes the right of the screen; the backdrop is found left of it.
const LEFT_SHARE: u32 = 72;

/// How far in from each side of `r` the sign starts, [left, right, top, bottom], or None
/// for a side where too few lines start on the backdrop (the box is drawn across the
/// sign's frame or post) or no backdrop shows. Each side takes its outermost lines (a
/// stray one aside), so a banner's zigzag top and torn bottom stay inside.
pub fn depths(shot: &RgbImage, r: ScreenRect) -> [Option<i32>; 4] {
    let Some(bg) = colour(shot) else { return [None; 4] };
    let is_bg = |x: i32, y: i32| {
        x >= 0 && y >= 0 && x < shot.width() as i32 && y < shot.height() as i32 && close(shot.get_pixel(x as u32, y as u32).0, bg)
    };
    let walk = |start: (i32, i32), step: (i32, i32), max: i32| -> Option<i32> {
        if !is_bg(start.0, start.1) {
            return None;
        }
        let mut run = 0;
        for i in 0..max {
            if is_bg(start.0 + step.0 * i, start.1 + step.1 * i) {
                run = 0;
            } else {
                run += 1;
                if run == RUN {
                    return Some(i - RUN + 1);
                }
            }
        }
        None
    };
    let lines = |n: i32| (1..=LINES).map(move |k| n * k / (LINES + 1));
    let (half_w, half_h) = (r.w / 2, r.h / 2);
    let side = |mut v: Vec<i32>| {
        v.sort_unstable();
        (v.len() >= MIN_LINES).then(|| v[v.len() / 6])
    };
    [
        side(lines(r.h).filter_map(|dy| walk((r.x, r.y + dy), (1, 0), half_w)).collect()),
        side(lines(r.h).filter_map(|dy| walk((r.x + r.w - 1, r.y + dy), (-1, 0), half_w)).collect()),
        side(lines(r.w).filter_map(|dx| walk((r.x + dx, r.y), (0, 1), half_h)).collect()),
        side(lines(r.w).filter_map(|dx| walk((r.x + dx, r.y + r.h - 1), (0, -1), half_h)).collect()),
    ]
}

fn close(p: [u8; 3], c: [u8; 3]) -> bool {
    (0..3).all(|k| (p[k] as i32 - c[k] as i32).abs() <= TOLERANCE)
}

/// The backdrop's colour: the most common colour left of the controls, if it covers a
/// good share of that part of the screen.
fn colour(shot: &RgbImage) -> Option<[u8; 3]> {
    let w = shot.width() * LEFT_SHARE / 100;
    let samples: Vec<[u8; 3]> =
        (0..shot.height()).step_by(4).flat_map(|y| (0..w).step_by(4).map(move |x| shot.get_pixel(x, y).0)).collect();
    let mut bins: HashMap<u16, (u32, [u32; 3])> = HashMap::new();
    for p in &samples {
        let key = ((p[0] as u16 >> 4) << 8) | ((p[1] as u16 >> 4) << 4) | (p[2] as u16 >> 4);
        let e = bins.entry(key).or_insert((0, [0; 3]));
        e.0 += 1;
        for (sum, &v) in e.1.iter_mut().zip(p.iter()) {
            *sum += v as u32;
        }
    }
    let (n, sum) = bins.into_values().max_by_key(|b| b.0)?;
    let c = [(sum[0] / n) as u8, (sum[1] / n) as u8, (sum[2] / n) as u8];
    let share = samples.iter().filter(|&&p| close(p, c)).count() as f32 / samples.len().max(1) as f32;
    (share >= MIN_SHARE).then_some(c)
}

#[cfg(test)]
mod tests {
    use super::super::canvas_detect::refine;
    use super::*;

    fn shot(path: &str) -> Option<RgbImage> {
        image::open(path).ok().map(|i| i.to_rgb8())
    }

    fn snap(path: &str, b: (i32, i32, i32, i32)) -> Option<(i32, i32, i32, i32)> {
        let r = refine(&shot(path)?, ScreenRect { x: b.0, y: b.1, w: b.2, h: b.3 }).expect("snapped");
        Some((r.x, r.y, r.x + r.w, r.y + r.h))
    }

    fn near(got: (i32, i32, i32, i32), want: (i32, i32, i32, i32), tol: i32) {
        let ok = [(got.0, want.0), (got.1, want.1), (got.2, want.2), (got.3, want.3)].iter().all(|(g, w)| (g - w).abs() <= tol);
        assert!(ok, "edges {got:?}, expected about {want:?}");
    }

    #[test]
    fn the_sign_posts_plate_keeps_its_bevel() {
        // The plate runs x 134..767, y 429..745; its right edge is a lighter bevel.
        if let Some(e) = snap("docs/surfaces/town-sign-post.png", (118, 412, 668, 350)) {
            near(e, (134, 430, 767, 745), 3);
        }
    }

    #[test]
    fn banners_keep_their_zigzag_top_and_sides() {
        if let Some(e) = snap("docs/surfaces/banner-stand-zoomed-out.png", (640, 115, 210, 710)) {
            near(e, (656, 131, 825, 808), 5);
        }
        if let Some(e) = snap("docs/surfaces/banner-hanging-zoomed-out.png", (625, 112, 265, 935)) {
            near(e, (649, 133, 858, 995), 5);
        }
    }

    #[test]
    fn a_picture_frames_canvas_is_still_found_inside_the_frame() {
        // Box drawn on the frame: the backdrop isn't involved, the canvas colour is.
        if let Some(e) = snap("docs/neon/regular-editor-vertical.png", (835, 282, 316, 940)) {
            near(e, (860, 307, 1124, 1198), 3);
        }
    }

    #[test]
    fn no_backdrop_no_outline() {
        // Noise everywhere: no colour covers a quarter of the screen.
        let mut seed = 1u32;
        let img = RgbImage::from_fn(200, 100, |_, _| {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            image::Rgb([(seed >> 24) as u8, (seed >> 16) as u8, (seed >> 8) as u8])
        });
        assert_eq!(depths(&img, ScreenRect { x: 10, y: 10, w: 100, h: 60 }), [None; 4]);
    }
}
