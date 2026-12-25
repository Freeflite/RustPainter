// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! Plans the test images flat and with blend (glazing), renders them with the simulator
//! and saves side-by-side previews (source | flat | blend), zoomed crops and a summary
//! of the estimates. Uses the app's settings: profiles/calibrated.toml, the canvas from
//! setup/setup.json, and for the garden `--pixel-art --canvas 300x300 --detail 0.5`.
//!
//! cargo run --release -p rustpainter-core --example blend_demo -- [OUT_DIR] [SCENE...]
//!
//! Env overrides for experiments: BLEND_BASE, BLEND_GAIN, BLEND_MIN_R, BLEND_ALPHAS
//! ("0.1,0.3"), BLEND_KINDS ("soft,medium,hard"), BLEND_TEXTURE (texture weight, 0 = off),
//! BLEND_BUILDS_UP (1 = plan for dabs that build up).

use anyhow::Result;
use image::imageops::{self, FilterType};
use image::RgbImage;
use rustpainter_core::blend::{self, BlendCfg};
use rustpainter_core::estimate::estimate;
use rustpainter_core::planner::{self, Plan, PlanInput, Tip, UNPAINTED};
use rustpainter_core::profile::{BrushCfg, Profile};
use rustpainter_core::quantize::{fit_to_canvas, quantize, Fit, Resample};
use rustpainter_core::sim::{self, DabModel, Px};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::time::Instant;

/// A test image, the app settings it is planned with, flat colour counts to compare
/// with, and a crop (x, y, w, h) to zoom into.
struct Scene {
    name: &'static str,
    file: &'static str,
    canvas: Option<(u32, u32)>,
    detail: f32,
    pixel_art: bool,
    colors: usize,
    compare: &'static [usize],
    zoom: (u32, u32, u32, u32),
}

const SCENES: [Scene; 4] = [
    Scene { name: "garden", file: "beachGarden.png", canvas: Some((300, 300)), detail: 0.5, pixel_art: true, colors: 64, compare: &[32, 48], zoom: (110, 60, 120, 100) },
    Scene { name: "logo", file: "logo.jpg", canvas: None, detail: 1.0, pixel_art: false, colors: 8, compare: &[6, 12], zoom: (150, 120, 180, 140) },
    Scene { name: "lizard", file: "Lizard.png", canvas: None, detail: 1.0, pixel_art: false, colors: 16, compare: &[12, 24], zoom: (190, 30, 240, 230) },
    Scene { name: "tiger", file: "Tiger.jpg", canvas: None, detail: 1.0, pixel_art: false, colors: 48, compare: &[], zoom: (0, 140, 180, 120) },
];

fn main() -> Result<()> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let args: Vec<String> = std::env::args().skip(1).collect();
    let out = args.first().map(PathBuf::from).unwrap_or_else(|| root.join("target/blend_demo"));
    std::fs::create_dir_all(&out)?;
    let only: Vec<&str> = args.iter().skip(1).map(|s| s.as_str()).collect();
    let mut report = String::new();
    for sc in SCENES.iter().filter(|s| only.is_empty() || only.contains(&s.name)) {
        let start = report.len();
        run_scene(&root, &out, sc, &mut report)?;
        print!("{}", &report[start..]);
    }
    std::fs::write(out.join("summary.txt"), &report)?;
    println!("Images and summary.txt in {}", out.display());
    Ok(())
}

/// The app's profile handling: calibrated profile, setup canvas, `--detail`, `--canvas`.
fn profile(root: &Path, sc: &Scene) -> Result<Profile> {
    let mut prof: Profile = toml::from_str(&std::fs::read_to_string(root.join("profiles/calibrated.toml"))?)?;
    let v: Option<serde_json::Value> = std::fs::read_to_string(root.join("setup/setup.json")).ok().and_then(|t| serde_json::from_str(&t).ok());
    let cell = prof.canvas.cell_px;
    if let (Some(v), true) = (v, cell > 0.0) {
        let side = |k: &str| v["canvas"][k].as_f64().map(|p| (p as f32 / cell).round().max(1.0) as u32);
        if let (Some(w), Some(h)) = (side("w"), side("h")) {
            (prof.canvas.width, prof.canvas.height) = (w, h);
        }
    }
    let d = sc.detail;
    if (d - 1.0).abs() > 1e-6 {
        prof.brush.radii.iter_mut().for_each(|r| *r = (*r * d).max(0.5));
        prof.brush.radii.dedup_by(|a, b| (*a - *b).abs() < 1e-3);
        prof.planner.min_region_area = (prof.planner.min_region_area as f32 * d * d).round() as usize;
        prof.planner.raster_min_radius *= d;
        prof.timing.max_segment_px *= d;
    }
    if let Some((w, h)) = sc.canvas {
        (prof.canvas.width, prof.canvas.height) = (w, h);
    }
    if let Ok(v) = std::env::var("BLEND_BUILDS_UP") {
        prof.brush.opacity_builds_up = v == "1";
    }
    Ok(prof)
}

struct Run {
    label: String,
    plan: Plan,
    px: Vec<Px>,
    err: f32,
}

fn run_scene(root: &Path, out: &Path, sc: &Scene, r: &mut String) -> Result<()> {
    let prof = profile(root, sc)?;
    let (w, h) = (prof.canvas.width as usize, prof.canvas.height as usize);
    let resample = if sc.pixel_art { Resample::Nearest } else { Resample::Smooth };
    let src = fit_to_canvas(&image::open(root.join(sc.file))?.to_rgb8(), w as u32, h as u32, Fit::Contain, resample);
    let tip = if sc.pixel_art { Tip::Square } else { Tip::Round };
    let (dabs, base) = (DabModel::from(&prof.brush), sim::base_canvas(w, h, None));
    writeln!(r, "== {} ({}, canvas {w}x{h}, {} colours, radii {:?}, tip {tip:?})", sc.name, sc.file, sc.colors, prof.brush.radii)?;
    let start = vec![UNPAINTED; w * h];
    let mut runs: Vec<Run> = Vec::new();
    let mut blend_secs = 0.0;
    for &colors in std::iter::once(&sc.colors).chain(sc.compare) {
        let q = quantize(&src, prof.colors.mode, &[], colors, prof.planner.min_region_area)?;
        let inp = PlanInput { width: w, height: h, target: &q.index, palette: &q.palette, start: &start, radii: &prof.brush.radii, opacity: prof.brush.opacity, spill: 0.0, cfg: &prof.planner, tip };
        let render = |label: String, plan: Plan, dabs: &DabModel| {
            let px = sim::render(&plan, &q.palette, &base, dabs, |_, _, _| {});
            Run { label, err: sim::mean_error(&px, &src), plan, px }
        };
        runs.push(render(format!("flat {colors}"), planner::plan(&inp), &dabs));
        if colors != sc.colors {
            continue;
        }
        let t0 = Instant::now();
        let plan = blend::plan_with_blend(&inp, &src, &prof.brush, &BlendCfg { enabled: true, ..blend_cfg(&prof.blend) });
        blend_secs = t0.elapsed().as_secs_f64();
        let mut bare = plan.clone();
        bare.steps.retain(|s| s.solid());
        runs.push(render("  its flat base".into(), bare, &dabs));
        // Robustness: the same plan painted under the other opacity model.
        let other = DabModel::from(&BrushCfg { opacity_builds_up: !prof.brush.opacity_builds_up, ..prof.brush.clone() });
        runs.push(render(format!("  builds_up={}", !prof.brush.opacity_builds_up), plan.clone(), &other));
        runs.push(render(format!("blend {colors}"), plan, &dabs));
    }
    writeln!(r, "  {:<20} {:>7} {:>9} {:>6} {:>8}  UI changes (colour/size/brush/opacity)", "plan", "strokes", "time", "UI s", "error")?;
    for run in &runs {
        let e = estimate(&run.plan, &prof.timing).0;
        let s = e.seconds.round() as u64;
        let ui = format!("{}/{}/{}/{}", e.color_switches, e.brush_switches, e.kind_switches, e.opacity_switches);
        writeln!(r, "  {:<20} {:>7} {:>5}m{:02}s {:>6.0} {:>8.4}  {ui}", run.label, e.strokes, s / 60, s % 60, e.switch_s, run.err)?;
    }
    let blend_run = runs.iter().find(|run| run.label.starts_with("blend")).unwrap();
    let flat_colors = blend_run.plan.steps.iter().filter(|s| s.solid()).map(|s| s.color).collect::<std::collections::BTreeSet<_>>();
    writeln!(r, "  blend: {} flat colours of {}, planned in {blend_secs:.1}s; glazes:", flat_colors.len(), sc.colors)?;
    for s in blend_run.plan.steps.iter().filter(|s| !s.solid()) {
        writeln!(r, "    {} {:?} r={} op={:.2}: {} strokes", blend_run.plan.palette[s.color], s.brush, s.radius, s.opacity, s.strokes.len())?;
    }
    let imgs = [src.clone(), sim::to_image(w, h, &runs[0].px), sim::to_image(w, h, &blend_run.px)];
    side_by_side(&imgs, if w <= 320 { 3 } else { 2 }).save(out.join(format!("{}.png", sc.name)))?;
    // The zoom adds the flat plan closest to blend in paint time.
    let secs = |p: &Plan| estimate(p, &prof.timing).0.seconds;
    let same_time = runs.iter().filter(|r| r.label.starts_with("flat")).min_by(|a, b| (secs(&a.plan) - secs(&blend_run.plan)).abs().total_cmp(&(secs(&b.plan) - secs(&blend_run.plan)).abs())).unwrap();
    writeln!(r, "  zoom: source | {} | {} | {} (closest in time)", runs[0].label, blend_run.label, same_time.label)?;
    // The zoom, kept on the canvas (signs differ in size).
    let (x, y) = (sc.zoom.0.min(w as u32 - 1), sc.zoom.1.min(h as u32 - 1));
    let (cw, ch) = (sc.zoom.2.min(w as u32 - x), sc.zoom.3.min(h as u32 - y));
    let panels = imgs.iter().cloned().chain([sim::to_image(w, h, &same_time.px)]);
    let crops: Vec<RgbImage> = panels.map(|im| imageops::crop_imm(&im, x, y, cw, ch).to_image()).collect();
    side_by_side(&crops, 4).save(out.join(format!("{}_zoom.png", sc.name)))?;
    for run in &runs {
        let name = run.label.trim().replace([' ', '='], "_");
        sim::to_image(w, h, &run.px).save(out.join(format!("{}_{name}.png", sc.name)))?;
    }
    Ok(())
}

fn side_by_side(imgs: &[RgbImage], scale: u32) -> RgbImage {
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

/// The profile's blend settings, with overrides from BLEND_* env vars.
fn blend_cfg(base: &BlendCfg) -> BlendCfg {
    let mut c = base.clone();
    let get = |k: &str| std::env::var(k).ok();
    let num = |k: &str| get(k).and_then(|v| v.parse::<f32>().ok());
    if let Some(v) = num("BLEND_BASE") {
        c.base_colors = v as usize;
    }
    if let Some(v) = num("BLEND_GAIN") {
        c.min_gain_per_min = v;
    }
    if let Some(v) = num("BLEND_MIN_R") {
        c.min_radius = v;
    }
    if let Some(v) = get("BLEND_ALPHAS") {
        c.alphas = v.split(',').filter_map(|s| s.trim().parse().ok()).collect();
    }
    if let Some(v) = get("BLEND_KINDS") {
        (c.hard, c.medium, c.soft) = (v.contains("hard"), v.contains("medium"), v.contains("soft"));
    }
    if let Some(v) = num("BLEND_TEXTURE") {
        c.texture = v;
    }
    c
}
