// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! Shared by `plan` and `paint`: load a profile, then image -> colors -> stroke plan.

use crate::cli::PlanOpts;
use crate::game::setup_file::Setup;
use anyhow::{Context, Result};
use image::RgbImage;
use rustpainter_core::color::{self, Rgb};
use rustpainter_core::{blend, glow};
use rustpainter_core::planner::{self, Plan};
use rustpainter_core::profile::Profile;
use rustpainter_core::quantize::{self, Quantized};
use rustpainter_core::tone::Tone;
use std::fs;
use std::path::Path;
use std::time::Instant;

pub const BUILTIN_PROFILE: &str = include_str!("../profiles/rust-default.toml");
pub const CALIBRATED_PROFILE: &str = "profiles/calibrated.toml";

/// Where a profile came from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProfileSource {
    File(String),
    Builtin,
}

/// `path`, else profiles/calibrated.toml if it exists, else the built-in profile.
pub fn load_profile(path: Option<&Path>) -> Result<(Profile, ProfileSource)> {
    let calibrated = Path::new(CALIBRATED_PROFILE);
    let path = path.or(calibrated.exists().then_some(calibrated));
    match path {
        Some(p) => {
            let text = fs::read_to_string(p).with_context(|| format!("reading profile {}", p.display()))?;
            let prof = toml::from_str(&text).with_context(|| format!("parsing profile {}", p.display()))?;
            Ok((prof, ProfileSource::File(p.display().to_string())))
        }
        None => Ok((builtin_profile()?, ProfileSource::Builtin)),
    }
}

pub fn builtin_profile() -> Result<Profile> {
    toml::from_str(BUILTIN_PROFILE).context("parsing the built-in profile")
}

/// Sizes the canvas grid to the sign: its own texture pixels and brush SIZE when setup
/// measured them, else calibration's. Each kind of sign has its own texture resolution,
/// so the grid can't come from calibration alone. Returns whether it changed anything.
pub fn fit_to_setup(prof: &mut Profile, setup: &Setup) -> bool {
    if prof.canvas.cell_px <= 0.0 {
        return false;
    }
    let measured = setup.size_scale.filter(|s| *s > 0.0);
    if let Some(t) = setup.texel_px.filter(|t| *t >= 1.0) {
        // A cell per texel. Without a measured SIZE, the game counts SIZE in texels.
        prof.brush.size_scale = measured.unwrap_or(prof.brush.size_scale * t / prof.canvas.cell_px);
        prof.canvas.cell_px = t;
    } else if let Some(s) = measured {
        // Texels too fine to see: a cell is one SIZE unit wide, as calibration takes it.
        prof.brush.size_scale = s;
        prof.canvas.cell_px = (2.0 * s).max(1.0);
    }
    let cell = prof.canvas.cell_px;
    prof.canvas.width = (setup.canvas.w as f32 / cell).round().max(1.0) as u32;
    prof.canvas.height = (setup.canvas.h as f32 / cell).round().max(1.0) as u32;
    true
}

/// Finer placement: the grid gets `detail` cells per smallest dot, and every size in
/// cells (brush radii, speck area, segment length) scales to match.
pub fn apply_detail(prof: &mut Profile, detail: f32) {
    if detail <= 0.0 || (detail - 1.0).abs() < 1e-6 {
        return;
    }
    prof.canvas.width = (prof.canvas.width as f32 * detail).round().max(1.0) as u32;
    prof.canvas.height = (prof.canvas.height as f32 * detail).round().max(1.0) as u32;
    prof.canvas.cell_px /= detail;
    // A brush narrower than one grid cell would leave gaps between neighbouring dots.
    prof.brush.radii.iter_mut().for_each(|r| *r = (*r * detail).max(0.5));
    prof.brush.radii.dedup_by(|a, b| (*a - *b).abs() < 1e-3);
    prof.planner.min_region_area = (prof.planner.min_region_area as f32 * detail * detail).round() as usize;
    prof.planner.raster_min_radius *= detail;
    prof.timing.max_segment_px *= detail;
}

/// Command-line overrides (applied after `fit_to_setup` and `apply_detail`, so
/// --canvas still wins).
pub fn apply_opts(prof: &mut Profile, o: &PlanOpts) {
    if let Some(c) = o.colors {
        prof.colors.max_colors = c;
    }
    if let Some((w, h)) = o.canvas {
        prof.canvas.width = w;
        prof.canvas.height = h;
    }
    if let Some(m) = o.min_area {
        prof.planner.min_region_area = m;
    }
    if o.blank.is_some() {
        prof.canvas.blank = o.blank.clone();
    }
    if o.glow {
        prof.glow.enabled = true;
    }
    if o.blend {
        prof.blend.enabled = true;
        // Weigh paint time with this PC's measured timing.
        prof.blend.timing = Some(prof.timing.clone());
        if let Some(t) = o.trim {
            prof.blend.set_trim(t);
        }
        if let Some(t) = o.texture {
            prof.blend.texture = t.max(0.0);
        }
    }
}

pub struct Planned {
    /// The image fitted to the canvas.
    pub src: RgbImage,
    pub q: Quantized,
    pub start: Vec<u16>,
    pub blank: Option<Rgb>,
    pub plan: Plan,
    pub secs: f64,
}

pub fn open_image(image: &Path) -> Result<RgbImage> {
    Ok(image::open(image).with_context(|| format!("opening {}", image.display()))?.to_rgb8())
}

/// The part of `img` that `--crop` keeps (clamped to the image), or all of it.
pub fn crop(img: RgbImage, crop: Option<(u32, u32, u32, u32)>) -> RgbImage {
    let Some((x, y, w, h)) = crop else { return img };
    let x = x.min(img.width().saturating_sub(1));
    let y = y.min(img.height().saturating_sub(1));
    let w = w.clamp(1, img.width() - x);
    let h = h.clamp(1, img.height() - y);
    image::imageops::crop_imm(&img, x, y, w, h).to_image()
}

pub fn make_plan_from(img: RgbImage, prof: &Profile, o: &PlanOpts) -> Result<Planned> {
    let t0 = Instant::now();
    let (w, h) = (prof.canvas.width as usize, prof.canvas.height as usize);
    let mut img = crop(img, o.crop);
    if let Some(sigma) = o.smooth.filter(|s| *s > 0.0) {
        img = image::imageops::blur(&img, sigma);
    }
    let resample = if o.pixel_art { quantize::Resample::Nearest } else { quantize::Resample::Smooth };
    let mut src = quantize::fit_to_canvas(&img, w as u32, h as u32, o.fit.into(), resample);
    if o.denoise {
        src = quantize::median3(&src);
    }
    if let Some(t) = o.tone {
        src = Tone::from(t).apply(&src);
    }
    let fixed: Vec<Rgb> = prof.colors.palette.iter().map(|s| color::parse_hex(s)).collect::<Result<_>>()?;
    let q = quantize::quantize(&src, prof.colors.mode, &fixed, prof.colors.max_colors, prof.planner.min_region_area)?;
    let blank = prof.canvas.blank.as_deref().map(color::parse_hex).transpose()?;
    let start_state = blank.and_then(|b| q.closest_within(b, 0.03)).unwrap_or(planner::UNPAINTED);
    let start = vec![start_state; w * h];
    let input = planner::PlanInput {
        width: w,
        height: h,
        target: &q.index,
        palette: &q.palette,
        start: &start,
        radii: &prof.brush.radii,
        opacity: prof.brush.opacity,
        spill: o.spill,
        cfg: &prof.planner,
        tip: if o.square_brush() { planner::Tip::Square } else { planner::Tip::Round },
    };
    let plan = if prof.glow.enabled {
        glow::plan_with_glow(&input, &src, &prof.brush, &prof.glow)
    } else if prof.blend.enabled {
        blend::plan_with_blend(&input, &src, &prof.brush, &prof.blend)
    } else {
        planner::plan(&input)
    };
    Ok(Planned { src, q, start, blank, plan, secs: t0.elapsed().as_secs_f64() })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::rect::ScreenRect;

    #[test]
    fn a_signs_texels_set_the_grid_and_brush_sizes() {
        let mut prof = builtin_profile().unwrap();
        prof.canvas.cell_px = 1.7235;
        prof.brush.size_scale = 0.86175;
        let r = ScreenRect { x: 0, y: 0, w: 623, h: 461 };
        let mut setup = Setup { screen_w: 2560, screen_h: 1440, canvas: r, controls: r, texel_px: None, size_scale: None, neon: None };
        let mut p = prof.clone();
        fit_to_setup(&mut p, &setup);
        assert_eq!((p.canvas.width, p.canvas.height), (361, 267));
        setup.texel_px = Some(2.4637);
        let mut p = prof.clone();
        fit_to_setup(&mut p, &setup);
        assert_eq!((p.canvas.width, p.canvas.height), (253, 187));
        // The game counts SIZE in texels: a dot one texel wide is SIZE 1.
        assert!((p.brush.size_for_radius(2.4637 / 2.0) - 1.0).abs() < 1e-3);
    }
}
