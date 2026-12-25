// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! `plan` and `paint` at a neon sign: the sign set up is a neon one, so the picture (or
//! --text, or --frames) becomes frames and a neon plan. `plan` writes a preview of every
//! frame; `paint` then paints it in the game.

use crate::cli::{NeonOpts, PlanOpts};
use crate::game::setup_file::Setup;
use crate::neon::frames::{self, FrameInput, NeonSource, TextSpec};
use crate::neon::job::{paint_neon, NeonJob, NeonOutcome};
use crate::neon::paint::NeonPosition;
use crate::neon::planning::{self, NeonPlanned};
use crate::out::say;
use crate::pipeline;
use crate::report::fmt_dur;
use anyhow::{bail, Context, Result};
use image::RgbaImage;
use rustpainter_core::anim::Preset;
use rustpainter_core::neon::{self, NeonCfg};
use rustpainter_core::profile::Profile;
use std::fs;
use std::path::Path;
use std::sync::Arc;

/// The preset named `name` ("scroll-left", "Scroll left", "spin", ...).
pub fn preset_named(name: &str) -> Result<Preset> {
    let norm = |s: &str| s.to_lowercase().replace(['-', '_', ' '], "");
    Preset::ALL.into_iter().find(|p| norm(p.name()) == norm(name)).with_context(|| {
        let all: Vec<String> = Preset::ALL.iter().map(|p| p.name().to_lowercase().replace(' ', "-")).collect();
        format!("no animation called \"{name}\"; pick one of: {}", all.join(", "))
    })
}

/// Plans `image` (or the text / frames in `n`) for the neon sign in `setup`, and writes
/// a preview of each frame to `out`.
pub fn plan(image: &Path, o: &PlanOpts, n: &NeonOpts, setup: &Setup, prof: &Profile, out: &Path) -> Result<NeonPlanned> {
    let Some(sign) = &setup.neon else { bail!("the sign set up isn't a neon sign") };
    // With --text the image isn't used (but the command line still wants one).
    let mut pictures = Vec::new();
    if n.text.is_none() {
        pictures.push(Arc::new(open_rgba(image)?));
        for p in &n.frames {
            pictures.push(Arc::new(open_rgba(p)?));
        }
    }
    let source = match (&n.text, n.frames.is_empty()) {
        (Some(_), _) => NeonSource::Text,
        (None, false) => NeonSource::Pictures,
        (None, true) => NeonSource::Picture,
    };
    let text = TextSpec { text: n.text.clone().unwrap_or_default(), font: n.font.clone(), ..TextSpec::default() };
    let preset = n.preset.as_deref().map(preset_named).transpose()?.unwrap_or(Preset::Still);
    let grid = sign.grid(setup.canvas);
    let input = FrameInput { source, pictures: &pictures, text: &text, preset, frames: sign.frames(), aspect: grid.aspect() };
    let built = frames::build(&input)?;
    let cfg = NeonCfg { style: n.neon_style.into(), max_colors: o.colors.unwrap_or(NeonCfg::default().max_colors), ..NeonCfg::default() };
    let planned = planning::plan(&built, &grid, &cfg, prof, source == NeonSource::Text);
    fs::create_dir_all(out)?;
    for k in 0..planned.plan.frames.len() {
        neon::preview(&planned.plan, k, grid.stretch, 3).save(out.join(format!("neon_frame{}.png", k + 1)))?;
    }
    let p = &planned.plan;
    say!("{}. {:?} style, {} x {} cells: about {} of painting.", sign.describe(), p.style, grid.w, grid.h, fmt_dur(planned.est_secs));
    for (k, f) in p.frames.iter().enumerate() {
        let strokes: usize = f.steps.iter().map(|s| s.strokes.len()).sum();
        let how = if f.copy_previous { "copy the frame before, then fix" } else { "fresh" };
        say!("  frame {}: {how}, {} steps, {strokes} strokes", k + 1, f.steps.len());
    }
    say!("Previews: {}", out.join("neon_frame1.png").display());
    Ok(planned)
}

/// `paint` at a neon sign.
pub fn paint(image: &Path, o: &PlanOpts, n: &NeonOpts, setup_dir: &Path, setup: &Setup, out: &Path, any_window: bool) -> Result<()> {
    let (prof, _) = pipeline::load_profile(o.profile.as_deref())?;
    let planned = plan(image, o, n, setup, &prof, out)?;
    let job = NeonJob { setup_dir, setup, prof: &prof, planned: &planned, from: NeonPosition::default(), any_window, out };
    if let NeonOutcome::Stopped(at) = paint_neon(&job)? {
        say!("Stopped at frame {}, step {}, stroke {}. Resume from the window, or paint again.", at.frame + 1, at.step, at.stroke);
    }
    Ok(())
}

fn open_rgba(p: &Path) -> Result<RgbaImage> {
    Ok(image::open(p).with_context(|| format!("opening {}", p.display()))?.to_rgba8())
}
