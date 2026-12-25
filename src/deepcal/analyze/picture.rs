// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! A picture of every footprint as the analysis read it: one row per brush (in the
//! order of `ALL_BRUSHES`), one column per size from small to large, each mark scaled
//! to fill its tile. White is full coverage; the faint grey around marks is glow.

use super::spots::Example;
use crate::deepcal::spec::ALL_BRUSHES;
use image::{Rgb, RgbImage};

const TILE: u32 = 128;
const GAP: u32 = 4;

pub fn footprints(examples: &[Example]) -> RgbImage {
    let mut radii: Vec<f32> = examples.iter().map(|e| e.radius_px).collect();
    radii.sort_by(f32::total_cmp);
    radii.dedup();
    let cols = radii.len().max(1) as u32;
    let rows = ALL_BRUSHES.len() as u32;
    let mut img = RgbImage::from_pixel(cols * (TILE + GAP) + GAP, rows * (TILE + GAP) + GAP, Rgb([60, 20, 20]));
    for e in examples {
        let col = radii.iter().position(|&r| r == e.radius_px).unwrap_or(0) as u32;
        let row = ALL_BRUSHES.iter().position(|&b| b == e.brush).unwrap_or(0) as u32;
        let (ox, oy) = (GAP + col * (TILE + GAP), GAP + row * (TILE + GAP));
        // The tile spans 1.5 radii each way from the mark's centre.
        let span = 3.0 * e.radius_px;
        for v in 0..TILE {
            for u in 0..TILE {
                let x = e.centre[0] + (u as f32 / TILE as f32 - 0.5) * span;
                let y = e.centre[1] + (v as f32 / TILE as f32 - 0.5) * span;
                let a = e.cover.at(x.round() as i32, y.round() as i32).clamp(0.0, 1.0);
                let g = (a * 255.0).round() as u8;
                img.put_pixel(ox + u, oy + v, Rgb([g, g, g]));
            }
        }
    }
    img
}
