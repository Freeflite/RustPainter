// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! Finds the colour picker's hue strip, the anchor for reading the neon panel, plus the
//! small pixel helpers the panel reader shares.
//!
//! The strip is a band of columns in the right half of the screen, each holding a long run
//! of vivid colour whose hue covers at least 5 sixths of the colour wheel. The colour square
//! beside it is vivid too, but has a single hue per column, so it never passes.

use image::RgbImage;

/// The hue strip: centre column, top row and height in pixels (about 312 at 1440p).
pub(super) struct Strip {
    pub xc: f32,
    pub top: f32,
    pub h: f32,
}

impl Strip {
    /// Screen x at `dx` strip heights right of the strip's centre.
    pub fn xf(&self, dx: f32) -> f32 {
        self.xc + dx * self.h
    }

    /// Screen point at (`dx`, `dy`) strip heights from the strip's centre column and top row.
    pub fn at(&self, dx: f32, dy: f32) -> (i32, i32) {
        (self.xf(dx).round() as i32, (self.top + dy * self.h).round() as i32)
    }
}

/// A pixel as signed channels, clamped to the image.
pub(super) fn px(shot: &RgbImage, x: i32, y: i32) -> [i32; 3] {
    let x = x.clamp(0, shot.width() as i32 - 1) as u32;
    let y = y.clamp(0, shot.height() as i32 - 1) as u32;
    shot.get_pixel(x, y).0.map(i32::from)
}

/// Runs of true in a mask as (first, last) indices, joining runs split by up to `gap` falses.
pub(in crate::game) fn runs(mask: impl Iterator<Item = bool>, gap: usize) -> Vec<(usize, usize)> {
    let mut out: Vec<(usize, usize)> = Vec::new();
    for i in mask.enumerate().filter(|p| p.1).map(|p| p.0) {
        if let Some(r) = out.last_mut().filter(|r| i - r.1 <= gap + 1) {
            r.1 = i;
        } else {
            out.push((i, i));
        }
    }
    out
}

fn vivid(p: [i32; 3]) -> bool {
    let (mx, mn) = (p[0].max(p[1]).max(p[2]), p[0].min(p[1]).min(p[2]));
    mx >= 140 && (mx - mn) * 10 >= mx * 6
}

/// Which sixth of the colour wheel a vivid colour is in (0 = red to yellow, on round).
fn sextant([r, g, b]: [i32; 3]) -> u32 {
    if r >= g && r >= b {
        if g >= b { 0 } else { 5 }
    } else if g >= b {
        if r >= b { 1 } else { 2 }
    } else if g >= r {
        3
    } else {
        4
    }
}

/// The tallest band of hue-sweeping columns that is about as wide as a hue strip
/// (a sixth of its height).
pub(super) fn find(shot: &RgbImage) -> Option<Strip> {
    let (w, h) = (shot.width() as usize, shot.height() as usize);
    let x0 = w / 2;
    let raw = shot.as_raw();
    let at = |x: usize, y: usize| {
        let i = (y * w + x) * 3;
        [raw[i], raw[i + 1], raw[i + 2]].map(i32::from)
    };
    // Longest vivid run per column, sampling every other row: (samples, first row).
    let (mut cur, mut best) = (vec![0usize; w - x0], vec![(0usize, 0usize); w - x0]);
    for y in (0..h).step_by(2) {
        for (i, (c, b)) in cur.iter_mut().zip(best.iter_mut()).enumerate() {
            *c = if vivid(at(x0 + i, y)) { *c + 1 } else { 0 };
            if *c > b.0 {
                *b = (*c, y + 2 - 2 * *c);
            }
        }
    }
    let sweeps = |i: usize| {
        let (n, y0) = best[i];
        let seen = (0..n).fold(0u32, |m, k| m | 1 << sextant(at(x0 + i, y0 + 2 * k)));
        2 * n >= h / 10 && seen.count_ones() >= 5
    };
    // The hue marker's triangles cut into the strip's sides at one height, so the band can
    // come out narrow: measure the width across the strip at 3 heights and take the median.
    let across = |xm: usize, y: usize| {
        let (mut l, mut r) = (xm, xm);
        while l > 0 && vivid(at(l - 1, y)) {
            l -= 1;
        }
        while r + 1 < w && vivid(at(r + 1, y)) {
            r += 1;
        }
        (l, r)
    };
    let bands = runs((0..w - x0).map(sweeps), 1);
    bands
        .into_iter()
        .filter_map(|(a, b)| {
            let xm = x0 + (a + b) / 2;
            let (top, bottom) = runs((0..h).map(|y| vivid(at(xm, y))), 0).into_iter().max_by_key(|r| r.1 - r.0)?;
            let mut spans = [1, 2, 3].map(|k| across(xm, top + k * (bottom - top) / 4));
            spans.sort_by_key(|s| s.1 - s.0);
            let (l, r) = spans[1];
            let (len, width) = ((bottom - top + 1) as f32, (r - l + 1) as f32);
            let strip = Strip { xc: (l + r) as f32 / 2.0, top: top as f32, h: len };
            (width >= 0.1 * len && width <= 0.22 * len).then_some(strip)
        })
        .max_by(|p, q| p.h.total_cmp(&q.h))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn neon_sextants_go_round_the_wheel() {
        let hues = [[255, 64, 0], [128, 255, 0], [0, 255, 128], [0, 128, 255], [128, 0, 255], [255, 0, 128]];
        assert_eq!(hues.map(sextant), [0, 1, 2, 3, 4, 5]);
    }

    #[test]
    fn neon_runs_join_small_gaps() {
        let m = [false, true, true, false, true, false, false, false, true].into_iter();
        assert_eq!(runs(m, 1), vec![(1, 4), (8, 8)]);
    }

    /// Nothing assumes 2560x1440: the same capture shrunk to 1080p reads the same, scaled.
    #[test]
    fn neon_panel_reads_a_1080p_screen() {
        let Some(big) = super::super::tests::shot("docs/neon/capture-animated-brushes.png") else { return };
        let small = image::imageops::resize(&big, 1920, 1080, image::imageops::FilterType::Triangle);
        let p = super::super::detect(&small).expect("neon panel");
        let s = find(&small).expect("hue strip");
        assert!((s.h - 312.0 * 0.75).abs() <= 2.0, "strip height {}", s.h);
        assert_eq!(p.frames.len(), 5);
        let scaled = |(x, y): (i32, i32)| ((x as f32 * 0.75).round() as i32, (y as f32 * 0.75).round() as i32);
        for (got, want) in [(p.tools[0], (2207, 476)), (p.sizes[3], (2367, 656)), (p.hex, (2463, 1084)), (p.frames[4], (2399, 216))] {
            let want = scaled(want);
            assert!((got.0 - want.0).abs() <= 4 && (got.1 - want.1).abs() <= 4, "got {got:?}, want {want:?}");
        }
    }
}
