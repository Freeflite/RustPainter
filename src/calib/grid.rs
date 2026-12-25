// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! Measures the sign being set up, in about 15 seconds: paints two thin diagonal lines
//! and three dots, and compares the canvas before and after.
//!
//! - The lines' stair steps fall on the sign's texture pixels (texels), so the edges of
//!   what changed show its grid (`paint::texels`). Comparing before with after drops the
//!   canvas's own weave, which repeats too.
//! - The dots' widths give how big each brush SIZE comes out on this sign.
//!
//! The painting covers the marks: its first layer paints the whole canvas.

use super::dab;
use super::probe::{dab as press_dab, drag, Probe};
use crate::game::controls::Controls;
use crate::game::driver::Driver;
use crate::game::layout::{BrushType, Tool};
use crate::paint::mapping::subdivide;
use crate::paint::texels::{self, Grid};
use anyhow::Result;
use image::RgbImage;
use rustpainter_core::profile::Profile;

/// The thin lines, as fractions of the canvas (clear of the dots).
const LINES: [[(f32, f32); 2]; 2] = [[(0.06, 0.24), (0.94, 0.92)], [(0.06, 0.92), (0.94, 0.34)]];
const LINE_SIZE: f32 = 1.0;
/// Mouse steps along a line, in screen px.
const SEGMENT_PX: f32 = 16.0;
const WAIT_MS: f32 = 60.0;
/// The dots: SIZE and where, along the top.
const DOTS: [(f32, (f32, f32)); 3] = [(4.0, (0.25, 0.09)), (8.0, (0.50, 0.10)), (16.0, (0.78, 0.12))];
/// Dots narrower than this (screen px) are too small to measure reliably.
const MIN_DOT_PX: f32 = 4.0;

pub struct Measured {
    /// The sign's texel grid, when the screen shows one (texels at least 1.5 px).
    pub grid: Option<Grid>,
    /// Screen px of brush radius per SIZE on this sign.
    pub size_scale: Option<f32>,
    /// The dots measured: (SIZE, width in screen px).
    pub dots: Vec<(f32, f32)>,
}

pub fn run(d: &mut Driver, ctl: &mut Controls, probe: &Probe, prof: &Profile) -> Result<Measured> {
    ctl.select_tool(d, Tool::Brush)?;
    ctl.select_brush(d, BrushType::Hard)?;
    ctl.set_opacity(d, 1.0)?;
    ctl.set_spacing(d, prof.brush.spacing)?;
    let before = probe.snap(d)?;
    ctl.set_color(d, ink_for(&before))?;
    ctl.set_size(d, LINE_SIZE)?;
    for [a, b] in LINES {
        let pts = subdivide(&[probe.pt(a.0, a.1), probe.pt(b.0, b.1)], SEGMENT_PX);
        drag(d, &pts, WAIT_MS, prof.timing.vertex_ms.max(20.0))?;
    }
    for (size, (fx, fy)) in DOTS {
        ctl.set_size(d, size)?;
        press_dab(d, probe.pt(fx, fy), 100.0, prof.ui.dab_wiggle)?;
    }
    let after = probe.snap(d)?;

    let grid = texels::measure(&changes(&before, &after));
    let dots: Vec<(f32, f32)> = DOTS
        .iter()
        .filter_map(|&(size, (fx, fy))| {
            let m = dab::measure(&before, &after, probe.local(probe.pt(fx, fy)))?;
            (!m.touches_border && m.diameter >= MIN_DOT_PX).then_some((size, m.diameter))
        })
        .collect();
    Ok(Measured { grid, size_scale: scale_through_origin(&dots), dots })
}

/// Black on a light sign, white on a dark one.
fn ink_for(canvas: &RgbImage) -> [u8; 3] {
    let [r, g, b] = super::measure::average(canvas);
    let luma = 0.299 * r as f32 + 0.587 * g as f32 + 0.114 * b as f32;
    if luma > 110.0 { [0, 0, 0] } else { [255, 255, 255] }
}

/// How much each pixel changed (per channel), so only the new marks have edges.
fn changes(before: &RgbImage, after: &RgbImage) -> RgbImage {
    RgbImage::from_fn(after.width(), after.height(), |x, y| {
        let (p, q) = (before.get_pixel(x, y).0, after.get_pixel(x, y).0);
        image::Rgb([0, 1, 2].map(|k| p[k].abs_diff(q[k])))
    })
}

/// Radius per SIZE from (SIZE, width) pairs: width = 2 x scale x SIZE, fitted through
/// zero (as calibration does: no offset). None from fewer than two dots.
fn scale_through_origin(dots: &[(f32, f32)]) -> Option<f32> {
    if dots.len() < 2 {
        return None;
    }
    let (sd, ss) = dots.iter().fold((0.0, 0.0), |(sd, ss), &(s, w)| (sd + s * w, ss + s * s));
    Some(sd / ss / 2.0).filter(|s| *s > 0.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn size_scale_from_the_dots() {
        // A frame whose SIZE counts 2.46 px texels: SIZE 4 / 8 / 16 dots 9.9 / 19.7 / 39.4 px.
        let s = scale_through_origin(&[(4.0, 9.9), (8.0, 19.7), (16.0, 39.4)]).unwrap();
        assert!((s - 1.23).abs() < 0.01, "{s}");
        assert_eq!(scale_through_origin(&[(4.0, 9.9)]), None);
    }

    #[test]
    fn ink_stands_out_from_the_sign() {
        assert_eq!(ink_for(&RgbImage::from_pixel(8, 8, image::Rgb([210, 205, 190]))), [0, 0, 0]);
        assert_eq!(ink_for(&RgbImage::from_pixel(8, 8, image::Rgb([60, 40, 25]))), [255, 255, 255]);
    }

    #[test]
    fn only_new_marks_have_edges() {
        let weave = RgbImage::from_fn(40, 40, |x, y| image::Rgb([((x * 37 + y * 11) % 50 + 150) as u8; 3]));
        let mut after = weave.clone();
        after.put_pixel(10, 10, image::Rgb([0, 0, 0]));
        let c = changes(&weave, &after);
        assert_eq!(c.pixels().filter(|p| p.0 != [0, 0, 0]).count(), 1);
    }
}
