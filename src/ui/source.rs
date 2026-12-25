// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! The opened image: full-size pixels for planning, a texture for showing it.

use eframe::egui;
use super::preview::to_color_image;
use anyhow::{Context, Result};
use egui::{TextureHandle, TextureOptions};
use image::RgbImage;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Textures larger than this are shown downscaled (planning still uses every pixel).
const MAX_SHOWN: u32 = 2048;

pub struct Source {
    pub path: PathBuf,
    pub rgb: Arc<RgbImage>,
    pub tex: TextureHandle,
}

impl Source {
    pub fn open(path: &Path, ctx: &egui::Context) -> Result<Source> {
        let rgb = image::open(path).with_context(|| format!("couldn't open {}", path.display()))?.to_rgb8();
        let shown = if rgb.width().max(rgb.height()) > MAX_SHOWN {
            image::DynamicImage::ImageRgb8(rgb.clone()).thumbnail(MAX_SHOWN, MAX_SHOWN).to_rgb8()
        } else {
            rgb.clone()
        };
        let tex = ctx.load_texture("source", to_color_image(&shown), TextureOptions::LINEAR);
        Ok(Source { path: path.to_path_buf(), rgb: Arc::new(rgb), tex })
    }

    pub fn name(&self) -> String {
        self.path.file_name().map_or_else(|| self.path.display().to_string(), |n| n.to_string_lossy().into_owned())
    }
}
