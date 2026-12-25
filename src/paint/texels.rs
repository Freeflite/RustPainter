// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! A sign's own texture pixels (texels), read from a photo of its painted canvas. Paint
//! lands in square blocks a fixed number of screen pixels wide, so colour edges line up
//! on a regular grid: the strongest repeat in where edges fall, across and down.
//!
//! Each kind of sign has its own texture size, so how many screen pixels one texel takes
//! depends on the sign (a landscape picture frame measured 2.46 px against 1.72 px on the
//! square canvas calibration was done on). The game's brush SIZE counts texels too, so
//! both the plan's grid and the typed sizes follow the measured texel.

use crate::game::rect::ScreenRect;
use image::RgbImage;
use std::f32::consts::TAU;

/// Repeats looked for, in screen pixels.
const MIN_PITCH: f32 = 1.5;
const MAX_PITCH: f32 = 8.0;
const STEP: f32 = 0.002;
/// How far above the typical repeat the grid's must stand, on both axes.
const MIN_STRENGTH: f32 = 6.0;
/// Texels are square: across and down must agree this closely (the blank canvas's
/// weave also repeats, but differently across and down).
const AGREE: f32 = 0.015;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Grid {
    /// Screen pixels per texel.
    pub pitch: f32,
    /// Where the first texel edge falls from the photo's left and top edges, in pixels.
    pub first: [f32; 2],
    /// How far the repeat stands above the rest (the weaker axis).
    pub strength: f32,
}

/// The texel grid of a painted canvas photo, if it shows one clearly.
pub fn measure(img: &RgbImage) -> Option<Grid> {
    let (w, h) = (img.width() as usize, img.height() as usize);
    if w < 16 || h < 16 {
        return None;
    }
    let grey: Vec<f32> = img.pixels().map(|p| 0.299 * p[0] as f32 + 0.587 * p[1] as f32 + 0.114 * p[2] as f32).collect();
    let at = |x: usize, y: usize| grey[y * w + x];
    // Mean edge strength between neighbouring columns (then rows): the edge between
    // pixels i and i + 1 sits at i + 1.
    let across: Vec<f32> = (0..w - 1).map(|x| (0..h).map(|y| (at(x + 1, y) - at(x, y)).abs()).sum::<f32>() / h as f32).collect();
    let down: Vec<f32> = (0..h - 1).map(|y| (0..w).map(|x| (at(x, y + 1) - at(x, y)).abs()).sum::<f32>() / w as f32).collect();
    let (px, fx, sx) = repeat(&across)?;
    let (py, fy, sy) = repeat(&down)?;
    let pitch = (px + py) / 2.0;
    let agree = (px - py).abs() / pitch <= AGREE;
    let strength = sx.min(sy);
    (agree && strength >= MIN_STRENGTH).then_some(Grid { pitch, first: [fx, fy], strength })
}

/// The strongest repeat in an edge profile: (pitch, first edge, strength).
fn repeat(profile: &[f32]) -> Option<(f32, f32, f32)> {
    let mean = profile.iter().sum::<f32>() / profile.len() as f32;
    let g: Vec<f32> = profile.iter().map(|v| v - mean).collect();
    let wave = |p: f32| {
        let (mut re, mut im) = (0.0f32, 0.0f32);
        for (i, v) in g.iter().enumerate() {
            let a = TAU * (i as f32 + 1.0) / p;
            re += v * a.cos();
            im -= v * a.sin();
        }
        (re, im)
    };
    let size = |p: f32| {
        let (re, im) = wave(p);
        re.hypot(im)
    };
    let pitches: Vec<f32> = (0..).map(|k| MIN_PITCH + k as f32 * STEP).take_while(|p| *p < MAX_PITCH).collect();
    let sizes: Vec<f32> = pitches.iter().map(|&p| size(p)).collect();
    let (best, &top) = sizes.iter().enumerate().max_by(|a, b| a.1.total_cmp(b.1))?;
    let mut sorted = sizes.clone();
    sorted.sort_by(f32::total_cmp);
    let typical = sorted[sorted.len() / 2].max(1e-6);
    // Finer around the peak.
    let p = (-20..=20).map(|k| pitches[best] + k as f32 * STEP / 20.0).max_by(|a, b| size(*a).total_cmp(&size(*b)))?;
    let (re, im) = wave(p);
    let first = (-im.atan2(re) / TAU * p).rem_euclid(p);
    Some((p, first, top / typical))
}

/// The canvas box moved onto texel edges and cut to whole texels, so plan cells and
/// texels coincide.
pub fn snap(canvas: ScreenRect, g: &Grid) -> ScreenRect {
    let axis = |start: i32, len: i32, first: f32| {
        // The texel edge nearest the box's edge.
        let mut off = first.rem_euclid(g.pitch);
        if off > g.pitch / 2.0 {
            off -= g.pitch;
        }
        let n = ((len as f32 - off) / g.pitch).round().max(1.0);
        (start + off.round() as i32, (n * g.pitch).round() as i32)
    };
    let (x, w) = axis(canvas.x, canvas.w, g.first[0]);
    let (y, h) = axis(canvas.y, canvas.h, g.first[1]);
    ScreenRect { x, y, w, h }
}

/// Whether a measured grid shows the sign's texels are coarser than the cells `plan_cell`
/// screen pixels wide that were painted. Painting whole cells can't leave a finer or
/// cell-sized grid, nor (unless the picture itself repeats) one a whole number of cells
/// wide, so only a grid between those is taken as the sign's own.
pub fn coarser_than_plan(g: &Grid, plan_cell: f32) -> bool {
    let ratio = g.pitch / plan_cell;
    ratio > 1.04 && (ratio - ratio.round()).abs() > 0.05
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A canvas of random flat texels `pitch` screen pixels wide, the first edge at `first`.
    fn texel_photo(w: u32, h: u32, pitch: f32, first: [f32; 2]) -> RgbImage {
        let mut seed = 7u64;
        let mut rnd = move || {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (seed >> 33) as u32
        };
        let (cols, rows) = ((w as f32 / pitch) as usize + 3, (h as f32 / pitch) as usize + 3);
        let texels: Vec<[u8; 3]> = (0..cols * rows).map(|_| [rnd() as u8, rnd() as u8, rnd() as u8]).collect();
        RgbImage::from_fn(w, h, |x, y| {
            // Pixel centre, in texels from the texel before the first edge.
            let tx = ((x as f32 + 0.5 - first[0]) / pitch + 1.0).floor() as usize;
            let ty = ((y as f32 + 0.5 - first[1]) / pitch + 1.0).floor() as usize;
            image::Rgb(texels[ty * cols + tx])
        })
    }

    #[test]
    fn finds_the_texel_grid_and_where_it_starts() {
        let g = measure(&texel_photo(623, 462, 2.463, [0.3, 1.2])).expect("a grid");
        assert!((g.pitch - 2.463).abs() < 0.004, "{g:?}");
        assert!((g.first[0] - 0.3).abs() < 0.35 && (g.first[1] - 1.2).abs() < 0.35, "{g:?}");
        let snapped = snap(ScreenRect { x: 681, y: 434, w: 623, h: 462 }, &g);
        assert_eq!((snapped.x, snapped.y), (681, 435));
        assert_eq!((snapped.w as f32 / g.pitch).round(), 253.0);
        assert_eq!((snapped.h as f32 / g.pitch).round(), 187.0);
    }

    #[test]
    fn no_grid_in_noise_or_mismatched_repeats() {
        // Noise finer than any texel: every screen pixel its own colour.
        let noise = texel_photo(300, 200, 1.0, [0.0, 0.0]);
        assert_eq!(measure(&noise), None);
        // A weave that repeats every 5 px across but every 2.5 px down is not texels.
        let weave = RgbImage::from_fn(300, 200, |x, y| {
            let v = 120.0 + 20.0 * (TAU * x as f32 / 5.07).sin() + 20.0 * (TAU * y as f32 / 2.5).sin();
            image::Rgb([v as u8; 3])
        });
        assert_eq!(measure(&weave), None);
    }

    #[test]
    fn only_a_grid_between_whole_cells_counts() {
        let g = |pitch| Grid { pitch, first: [0.0; 2], strength: 10.0 };
        assert!(coarser_than_plan(&g(2.463), 1.7258));
        assert!(!coarser_than_plan(&g(1.73), 1.7258));
        assert!(!coarser_than_plan(&g(3.45), 1.7258));
        assert!(!coarser_than_plan(&g(1.2), 1.7258));
    }
}
