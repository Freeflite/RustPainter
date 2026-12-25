// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! Fit the image to the canvas and reduce it to a handful of flat colors.
//!
//! No dithering: dithering is what turns big flat areas into millions of dots.

mod fit;
mod palette;
mod specks;

use crate::color::{dist2, nearest, oklab, oklab_to_rgb, Lab, Rgb};
use crate::profile::ColorMode;
use anyhow::{bail, Result};
use image::RgbImage;
use palette::{bin_colors, dedupe, kmeans, reduce_fixed};
use specks::{compact, remove_specks};
use std::collections::HashMap;

pub use fit::{fit_to_canvas, median3, Fit, Resample};

pub struct Quantized {
    pub width: usize,
    pub height: usize,
    pub palette: Vec<Rgb>,
    /// Palette index per pixel, row-major.
    pub index: Vec<u16>,
}

impl Quantized {
    /// Palette entry within `max_dist` (Oklab) of `c`, if any.
    pub fn closest_within(&self, c: Rgb, max_dist: f32) -> Option<u16> {
        let l = oklab(c);
        self.palette
            .iter()
            .enumerate()
            .map(|(i, &p)| (i, dist2(oklab(p), l)))
            .filter(|&(_, d)| d <= max_dist * max_dist)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(i, _)| i as u16)
    }

    pub fn count(&self, color: usize) -> usize {
        self.index.iter().filter(|&&v| v as usize == color).count()
    }
}

pub fn quantize(src: &RgbImage, mode: ColorMode, fixed: &[Rgb], max_colors: usize, min_area: usize) -> Result<Quantized> {
    let (w, h) = (src.width() as usize, src.height() as usize);
    let px: Vec<Rgb> = src.pixels().map(|p| p.0).collect();
    let (labs, counts) = bin_colors(&px);
    let max_colors = max_colors.max(1);
    let palette: Vec<Rgb> = match mode {
        ColorMode::Free => kmeans(&labs, &counts, max_colors).into_iter().map(oklab_to_rgb).collect(),
        ColorMode::Fixed => {
            if fixed.is_empty() {
                bail!("colors.mode = \"fixed\" needs a non-empty colors.palette");
            }
            reduce_fixed(&labs, &counts, fixed, max_colors)
        }
    };
    let mut palette = dedupe(palette);
    let pal_lab: Vec<Lab> = palette.iter().map(|&c| oklab(c)).collect();
    let mut cache: HashMap<Rgb, u16> = HashMap::new();
    let mut index: Vec<u16> =
        px.iter().map(|&c| *cache.entry(c).or_insert_with(|| nearest(&pal_lab, oklab(c)) as u16)).collect();
    if min_area > 1 {
        remove_specks(&mut index, w, h, min_area);
    }
    compact(&mut palette, &mut index);
    Ok(Quantized { width: w, height: h, palette, index })
}
