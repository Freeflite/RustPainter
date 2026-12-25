// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! After a paint: photograph the canvas and say how it compares with the preview
//! (`verify`). Writes out/painted.png (the screenshot), out/check.png (preview |
//! painting read back as typed colours | where they differ) and out/check.txt.

use super::texels;
use super::verify::{verify, Verdict};
use crate::calib::probe::Probe;
use crate::game::driver::Driver;
use crate::game::setup_file::Setup;
use crate::out::say;
use anyhow::Result;
use image::{imageops, RgbImage};
use rustpainter_core::color::parse_hex;
use rustpainter_core::planner::Plan;
use rustpainter_core::profile::Profile;
use rustpainter_core::sim::{self, DabModel, Px};
use std::fmt::Write as _;
use std::fs;
use std::path::Path;

/// Photographs the canvas, compares it with the plan's preview, saves the pictures and
/// prints the verdict.
pub fn check(d: &mut Driver, setup: &Setup, setup_dir: &Path, plan: &Plan, prof: &Profile, out: &Path) -> Result<Verdict> {
    let shot = Probe::new(setup.canvas, (setup.screen_w, setup.screen_h)).snap(d)?;
    let palette: Vec<_> = plan.palette.iter().map(|h| parse_hex(h)).collect::<Result<_>>()?;
    let blank = prof.canvas.blank.as_deref().and_then(|b| parse_hex(b).ok());
    let dabs = DabModel::from(&prof.brush);
    let preview = sim::render(plan, &palette, &sim::base_canvas(plan.width, plan.height, blank), &dabs, |_, _, _| {});
    let v = verify(plan, &preview, &shot, &dabs);
    fs::create_dir_all(out)?;
    shot.save(out.join("painted.png"))?;
    picture(plan, &preview, &v).save(out.join("check.png"))?;
    let mut text = report(&v, setup, plan);
    let texels = learn_texels(&shot, setup, setup_dir, plan)?;
    text += &texels;
    fs::write(out.join("check.txt"), &text)?;
    say!("{}", text.lines().next().unwrap_or_default());
    if !texels.is_empty() {
        say!("{}", texels.trim_end());
    }
    say!("Preview, painting and where they differ: {}", out.join("check.png").display());
    Ok(v)
}

/// Reads the sign's texels off the photo. When they're coarser than the cells this paint
/// was planned on (fine detail can't survive then), saves them with the sign's setup so
/// the next plan uses them. Returns what to tell the user ("" when there's nothing new).
fn learn_texels(shot: &RgbImage, setup: &Setup, dir: &Path, plan: &Plan) -> Result<String> {
    let Some(g) = texels::measure(shot) else {
        return Ok(String::new());
    };
    let cell = setup.canvas.w as f32 / plan.width as f32;
    if !texels::coarser_than_plan(&g, cell) {
        return Ok(String::new());
    }
    let mut learnt = setup.clone();
    learnt.canvas = texels::snap(setup.canvas, &g);
    learnt.texel_px = Some(g.pitch);
    learnt.save(dir)?;
    let (w, h) = (learnt.canvas.w as f32 / g.pitch, learnt.canvas.h as f32 / g.pitch);
    Ok(format!(
        "This sign's canvas is {w:.0} x {h:.0} texture pixels ({:.2} screen px each), coarser than the {} x {} grid \
         this paint was planned on, so fine detail was lost.\nSaved with the sign's setup: from the next plan on, the \
         grid and brush sizes follow the sign's own texture pixels.\n",
        g.pitch, plan.width, plan.height
    ))
}

fn report(v: &Verdict, setup: &Setup, plan: &Plan) -> String {
    let cell = setup.canvas.w as f32 / plan.width as f32;
    let looks = match v.error {
        e if e < 0.03 => "matches the preview closely",
        e if e < 0.05 => "is close to the preview",
        _ => "differs from the preview noticeably",
    };
    let mut o = String::new();
    let _ = writeln!(o, "Checked the sign: it {looks} (step-back difference {:.4}).", v.error);
    let _ = writeln!(o, "Lined up: {} px right, {} px down of where it should be ({:.1} px per cell).", v.shift.0, v.shift.1, cell);
    let _ = writeln!(o, "Screen colours read back through {} solid cells.", v.samples);
    let _ = writeln!(o, "By kind of stroke (difference, and lightness painted minus preview):");
    for p in v.parts.iter().filter(|p| p.cells > 0) {
        let _ = writeln!(o, "  {:<12} {:>7} cells  {:.4}  {:+.3}", p.name, p.cells, p.error, p.lighter);
    }
    o
}

/// Preview | painting | difference (black = same, red to yellow = further apart), 2x.
fn picture(plan: &Plan, preview: &[Px], v: &Verdict) -> RgbImage {
    let (w, h) = (plan.width as u32, plan.height as u32);
    let img = |px: &[Px]| RgbImage::from_fn(w, h, |x, y| image::Rgb(px[(y * w + x) as usize].map(|c| c.round().clamp(0.0, 255.0) as u8)));
    let heat = RgbImage::from_fn(w, h, |x, y| {
        let t = (v.diff[(y * w + x) as usize] / 0.15).clamp(0.0, 1.0);
        image::Rgb([(t * 2.0).min(1.0), (t * 2.0 - 1.0).max(0.0), 0.0].map(|c| (c * 255.0) as u8))
    });
    let (gap, s) = (6, 2);
    let mut out = RgbImage::from_pixel(3 * w * s + 2 * gap, h * s, image::Rgb([60, 60, 60]));
    for (k, im) in [img(preview), img(&v.painted), heat].iter().enumerate() {
        let big = imageops::resize(im, w * s, h * s, imageops::FilterType::Nearest);
        imageops::overlay(&mut out, &big, (k as u32 * (w * s + gap)) as i64, 0);
    }
    out
}
