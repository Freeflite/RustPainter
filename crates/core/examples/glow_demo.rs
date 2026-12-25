// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! Plans the simple logo flat and with neon glow, renders both with the simulator under
//! both opacity models, and saves side-by-side previews (source | flat | glow).
//!
//! cargo run --release -p rustpainter-core --example glow_demo -- [OUT_DIR]

use anyhow::Result;
use image::imageops::{self, FilterType};
use image::RgbImage;
use rustpainter_core::color::{dist2, oklab, Rgb};
use rustpainter_core::edt::edt_sq;
use rustpainter_core::estimate::estimate;
use rustpainter_core::glow::{self, GlowCfg};
use rustpainter_core::planner::{self, BrushKind, Plan, PlanInput, UNPAINTED};
use rustpainter_core::profile::{ColorMode, Profile};
use rustpainter_core::quantize::{fit_to_canvas, quantize, Fit, Resample};
use rustpainter_core::sim::{self, DabModel};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

const SCALE: u32 = 3;

fn main() -> Result<()> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let out = std::env::args().nth(1).map(PathBuf::from).unwrap_or_else(|| root.join("target/glow_demo"));
    std::fs::create_dir_all(&out)?;
    let prof: Profile = toml::from_str(&std::fs::read_to_string(root.join("profiles/calibrated.toml"))?)?;
    let img = image::open(root.join("logo.jpg"))?.to_rgb8();
    let (w, h) = (204usize, 207usize);
    let src = fit_to_canvas(&img, w as u32, h as u32, Fit::Contain, Resample::Smooth);
    let q = quantize(&src, ColorMode::Free, &[], 9, 4)?;
    let start = vec![UNPAINTED; w * h];
    let inp = PlanInput {
        width: w,
        height: h,
        target: &q.index,
        palette: &q.palette,
        start: &start,
        radii: &prof.brush.radii,
        opacity: prof.brush.opacity,
        spill: 0.0,
        cfg: &prof.planner,
        tip: Default::default(),
    };
    let flat = planner::plan(&inp);
    let base = sim::base_canvas(w, h, None);
    let (flat_est, _) = estimate(&flat, &prof.timing);
    let mut report = String::new();
    let gcfg = GlowCfg { enabled: true, ..glow_cfg(&prof.glow) };
    let k = glow::classify(&q.palette, &q.index, gcfg.dim_lightness);
    writeln!(report, "palette {:?}\n{k:?}", flat.palette)?;
    let lines: Vec<bool> = q.index.iter().map(|&t| k.lines.contains(&(t as usize))).collect();
    let near: Vec<bool> = edt_sq(&lines, w, h).iter().map(|&d| d <= 144.0).collect();
    let mut plans: Vec<(bool, Plan)> = Vec::new();
    for builds_up in [true, false] {
        let mut brush = prof.brush.clone();
        brush.opacity_builds_up = builds_up;
        let t0 = std::time::Instant::now();
        let plan = glow::plan_with_glow(&inp, &src, &brush, &gcfg);
        let secs = t0.elapsed().as_secs_f64();
        let dabs = DabModel::from(&brush);
        let flat_px = sim::render(&flat, &q.palette, &base, &dabs, |_, _, _| {});
        let glow_px = sim::render(&plan, &q.palette, &base, &dabs, |_, _, _| {});
        let (est, _) = estimate(&plan, &prof.timing);
        let name = if builds_up { "builds_up" } else { "capped" };
        writeln!(report, "\n== opacity_builds_up = {builds_up} (planned in {secs:.2}s)")?;
        line(&mut report, "flat", &flat, &flat_est, sim::mean_error(&flat_px, &src))?;
        line(&mut report, "glow", &plan, &est, sim::mean_error(&glow_px, &src))?;
        writeln!(report, "  glow/flat time: {:.2}x", est.seconds / flat_est.seconds)?;
        let (fi, gi) = (sim::to_image(w, h, &flat_px), sim::to_image(w, h, &glow_px));
        let (fe, ge) = (split_error(&fi, &src, &near), split_error(&gi, &src, &near));
        writeln!(report, "  error within 12px of lines / elsewhere: flat {:.4} / {:.4}, glow {:.4} / {:.4}", fe.0, fe.1, ge.0, ge.1)?;
        let crop = |im: &RgbImage| imageops::crop_imm(im, 40, 25, 75, 75).to_image();
        side_by_side_at(&[crop(&src), crop(&fi), crop(&gi)], 6).save(out.join(format!("zoom_{name}.png")))?;
        for s in plan.steps.iter().filter(|s| s.brush == BrushKind::Soft) {
            let v: usize = s.strokes.iter().map(|st| st.len()).sum();
            writeln!(report, "  soft {} r={} op={:.2}: {} strokes, {v} points", plan.palette[s.color], s.radius, s.opacity, s.strokes.len())?;
        }
        let imgs = [src.clone(), sim::to_image(w, h, &flat_px), sim::to_image(w, h, &glow_px)];
        side_by_side(&imgs).save(out.join(format!("glow_{name}.png")))?;
        plans.push((builds_up, plan));
    }
    // Robustness: each glow plan painted under the other opacity model.
    let mut crossed = vec![src.clone()];
    for (builds_up, plan) in &plans {
        let mut brush = prof.brush.clone();
        brush.opacity_builds_up = !builds_up;
        let px = sim::render(plan, &q.palette, &base, &DabModel::from(&brush), |_, _, _| {});
        writeln!(report, "\nplanned builds_up={builds_up}, painted builds_up={}: mean error {:.4}", !builds_up, sim::mean_error(&px, &src))?;
        crossed.push(sim::to_image(w, h, &px));
    }
    side_by_side(&crossed).save(out.join("glow_crossed.png"))?;
    let target: Vec<Rgb> = q.index.iter().map(|&i| q.palette[i as usize]).collect();
    let timg = RgbImage::from_fn(w as u32, h as u32, |x, y| image::Rgb(target[y as usize * w + x as usize]));
    side_by_side(&[src.clone(), timg]).save(out.join("target.png"))?;
    std::fs::write(out.join("summary.txt"), &report)?;
    print!("{report}");
    println!("\nImages in {}", out.display());
    Ok(())
}

fn line(r: &mut String, name: &str, plan: &Plan, e: &rustpainter_core::estimate::Estimate, err: f32) -> std::fmt::Result {
    let secs = e.seconds.round() as u64;
    writeln!(
        r,
        "  {name}: {} steps, {} strokes, {} corners, {}m{:02}s (UI {:.0}s: {} colour, {} size, {} brush, {} opacity changes), mean Oklab error {err:.4}",
        plan.steps.len(),
        e.strokes,
        e.vertices,
        secs / 60,
        secs % 60,
        e.switch_s,
        e.color_switches,
        e.brush_switches,
        e.kind_switches,
        e.opacity_switches
    )
}

/// Mean Oklab error inside and outside `mask`.
fn split_error(img: &RgbImage, src: &RgbImage, mask: &[bool]) -> (f32, f32) {
    let mut acc = [(0.0f64, 0usize); 2];
    for ((p, s), &m) in img.pixels().zip(src.pixels()).zip(mask) {
        let a = &mut acc[usize::from(!m)];
        a.0 += dist2(oklab(p.0), oklab(s.0)).sqrt() as f64;
        a.1 += 1;
    }
    let mean = |a: (f64, usize)| (a.0 / a.1.max(1) as f64) as f32;
    (mean(acc[0]), mean(acc[1]))
}

fn side_by_side(imgs: &[RgbImage]) -> RgbImage {
    side_by_side_at(imgs, SCALE)
}

fn side_by_side_at(imgs: &[RgbImage], scale: u32) -> RgbImage {
    let gap = 6;
    let (w, h) = (imgs[0].width() * scale, imgs[0].height() * scale);
    let n = imgs.len() as u32;
    let mut out = RgbImage::from_pixel(n * w + (n - 1) * gap, h, image::Rgb([60, 60, 60]));
    for (i, im) in imgs.iter().enumerate() {
        let big = imageops::resize(im, w, h, FilterType::Nearest);
        imageops::overlay(&mut out, &big, (i as u32 * (w + gap)) as i64, 0);
    }
    out
}

/// The profile's glow settings, with overrides from GLOW_* env vars for experiments.
fn glow_cfg(base: &GlowCfg) -> GlowCfg {
    let mut c = base.clone();
    let get = |k: &str| std::env::var(k).ok().and_then(|v| v.parse::<f32>().ok());
    if let Some(v) = get("GLOW_DIM") {
        c.dim_lightness = v;
    }
    if let Some(v) = get("GLOW_STRENGTH") {
        c.strength = v;
    }
    if let Some(v) = get("GLOW_PASSES") {
        c.passes = v as usize;
    }
    if let Some(v) = get("GLOW_KEEP_PX") {
        c.keep_min_px = v as usize;
    }
    if let Some(v) = get("GLOW_KEEP_L") {
        c.keep_lightness = v;
    }
    c
}
