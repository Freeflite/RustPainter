// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! Simulates the plan and writes the preview images and plan.json.

use crate::pipeline::Planned;
use anyhow::Result;
use image::{imageops, RgbImage};
use rustpainter_core::profile::BrushCfg;
use rustpainter_core::{seen, sim};
use std::fs;
use std::io::BufWriter;
use std::path::Path;

/// How close the simulated painting comes.
pub struct Fidelity {
    /// Fraction of pixels exactly matching the reduced-colour target.
    pub matched: f64,
    /// How different it looks from the source image from a step back (`seen`, mean
    /// Oklab difference, lower is closer).
    pub error: f32,
}

/// The simulated painting, in memory (for the window).
pub struct Simulated {
    pub preview: RgbImage,
    pub target: RgbImage,
    pub fidelity: Fidelity,
}

/// Simulates the plan with `brush`'s dab model.
pub fn simulate(p: &Planned, brush: &BrushCfg) -> Simulated {
    let (w, h) = (p.plan.width, p.plan.height);
    let base = sim::base_canvas(w, h, p.blank);
    let result = sim::render(&p.plan, &p.q.palette, &base, &sim::DabModel::from(brush), |_, _, _| {});
    let miss = sim::mismatches(&result, &p.q.index, &p.q.palette);
    let missed = miss.iter().filter(|&&m| m).count();
    Simulated {
        preview: sim::to_image(w, h, &result),
        target: sim::index_image(w, h, &p.q.index, &p.q.palette),
        fidelity: Fidelity { matched: 1.0 - missed as f64 / (w * h) as f64, error: seen::mean_error(&result, &p.src) },
    }
}

/// Writes compare/preview/target/diff/source PNGs, per-layer snapshots and plan.json to
/// `out`, simulating soft and translucent strokes with `brush`'s model.
pub fn write_outputs(p: &Planned, out: &Path, brush: &BrushCfg) -> Result<Fidelity> {
    let (w, h) = (p.plan.width, p.plan.height);
    let layers = out.join("layers");
    fs::create_dir_all(&layers)?;
    for e in fs::read_dir(&layers)? {
        let path = e?.path();
        if path.extension().is_some_and(|x| x == "png") {
            fs::remove_file(path)?;
        }
    }
    let base = sim::base_canvas(w, h, p.blank);
    let mut snapshots: Vec<(usize, usize, RgbImage)> = Vec::new();
    let dabs = sim::DabModel::from(brush);
    let result = sim::render(&p.plan, &p.q.palette, &base, &dabs, |li, c, px| snapshots.push((li, c, sim::to_image(w, h, px))));
    for (li, c, im) in &snapshots {
        im.save(layers.join(format!("{:02}_{}.png", li + 1, &p.plan.palette[*c][1..])))?;
    }
    let miss = sim::mismatches(&result, &p.q.index, &p.q.palette);
    let target = sim::index_image(w, h, &p.q.index, &p.q.palette);
    let preview = sim::to_image(w, h, &result);
    p.src.save(out.join("source.png"))?;
    target.save(out.join("target.png"))?;
    preview.save(out.join("preview.png"))?;
    sim::diff_image(w, h, &result, &miss).save(out.join("diff.png"))?;
    side_by_side(&[&p.src, &target, &preview]).save(out.join("compare.png"))?;
    serde_json::to_writer(BufWriter::new(fs::File::create(out.join("plan.json"))?), &p.plan)?;
    let missed = miss.iter().filter(|&&m| m).count();
    Ok(Fidelity { matched: 1.0 - missed as f64 / (w * h) as f64, error: seen::mean_error(&result, &p.src) })
}

fn side_by_side(imgs: &[&RgbImage]) -> RgbImage {
    let gap = 8;
    let h = imgs.iter().map(|i| i.height()).max().unwrap_or(1);
    let w = imgs.iter().map(|i| i.width()).sum::<u32>() + gap * (imgs.len() as u32).saturating_sub(1);
    let mut out = RgbImage::from_pixel(w, h, image::Rgb([40, 40, 40]));
    let mut x = 0;
    for im in imgs {
        imageops::overlay(&mut out, *im, x as i64, 0);
        x += im.width() + gap;
    }
    out
}
