// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! Setup at a neon sign: the screenshot shows the neon editor, so read its panel, find
//! the mesh, save both, then measure the sign's brushes (one F9: 4 white dots painted on
//! frame 1 and erased again). Nothing to draw by hand.

use super::{report_stop, wait_for_f9};
use crate::game::driver::Driver;
use crate::game::neon_mesh;
use crate::game::neon_panel::NeonPanel;
use crate::game::rect::ScreenRect;
use crate::game::setup_file::{Setup, CHECK_FILE, SCREEN_FILE};
use crate::imgdraw;
use crate::neon::measure;
use crate::neon::sign::NeonSetup;
use crate::out::say;
use crate::pipeline;
use anyhow::{Context, Result};
use image::RgbImage;
use std::path::Path;

/// How far (screen px) the mesh may move and still be the same sign.
const NEAR: i32 = 6;

/// `measure`: whether to measure the brushes now (not when set up from a saved image).
pub fn run(dir: &Path, shot: &RgbImage, panel: NeonPanel, measure: bool) -> Result<()> {
    let mesh = neon_mesh::find(shot, &panel)
        .context("this is the neon editor, but the sign itself didn't show clearly: press the camera button and set up again")?;
    let neon = keep_known(dir, (shot.width(), shot.height()), mesh, NeonSetup::guess(panel.clone(), mesh));
    let setup = Setup {
        screen_w: shot.width(),
        screen_h: shot.height(),
        canvas: mesh,
        controls: panel.bounds,
        texel_px: None,
        size_scale: None,
        neon: Some(neon.clone()),
    };
    setup.save(dir)?;
    shot.save(dir.join(SCREEN_FILE))?;
    check_image(shot, &setup, &panel).save(dir.join(CHECK_FILE))?;
    say!("Found a {}.", neon.describe().to_lowercase());
    say!("  sign {}x{} at ({}, {}); check {} by eye.", mesh.w, mesh.h, mesh.x, mesh.y, dir.join(CHECK_FILE).display());
    if measure && !neon.measured {
        measure_now(dir, setup)?;
    }
    Ok(())
}

/// The same sign set up again keeps its measured brushes.
fn keep_known(dir: &Path, screen: (u32, u32), mesh: ScreenRect, mut neon: NeonSetup) -> NeonSetup {
    let Ok(old) = Setup::load(dir) else { return neon };
    let Some(o) = old.neon.filter(|o| o.measured) else { return neon };
    let (a, b) = (old.canvas, mesh);
    let near = [(a.x, b.x), (a.y, b.y), (a.x + a.w, b.x + b.w), (a.y + a.h, b.y + b.h)].iter().all(|(p, q)| (p - q).abs() <= NEAR);
    if near && (old.screen_w, old.screen_h) == screen && o.panel.frames.len() == neon.panel.frames.len() {
        (neon.dab_px, neon.stretch, neon.offset_px, neon.measured) = (o.dab_px, o.stretch, o.offset_px, true);
    }
    neon
}

fn measure_now(dir: &Path, mut setup: Setup) -> Result<()> {
    say!("Now RustPainter measures this sign's brushes: it paints 4 white dots near the top left of frame 1 and");
    say!("erases them again (about 15 seconds). Click into Rust, then press F9 (Esc skips; plans then guess the sizes).");
    if !wait_for_f9() {
        return Ok(());
    }
    let (prof, _) = pipeline::load_profile(None)?;
    let mut neon = setup.neon.clone().expect("a neon setup");
    let mut d = Driver::new(true).showing("measuring the neon sign", &setup);
    let screen = (setup.screen_w, setup.screen_h);
    let result = d.check().and_then(|_| measure::run(&mut d, &mut neon, setup.canvas, screen, &prof));
    d.release();
    drop(d);
    if let Err(e) = result {
        return report_stop(e);
    }
    let [a, b, c, e] = neon.dab_px;
    say!("  Brush sizes paint {a:.0}, {b:.0}, {c:.0} and {e:.0} px across on screen.");
    if (neon.stretch - 1.0).abs() > 0.05 {
        say!("  This sign's texture pixels are {:.2}x taller than wide; plans allow for it.", neon.stretch);
    }
    setup.neon = Some(neon);
    setup.save(dir)?;
    say!("Saved the measurements with the setup.");
    Ok(())
}

/// The screenshot with the sign and every control RustPainter will click marked on it.
fn check_image(shot: &RgbImage, s: &Setup, p: &NeonPanel) -> RgbImage {
    let mut img = shot.clone();
    imgdraw::rect(&mut img, s.canvas.x, s.canvas.y, s.canvas.w, s.canvas.h, 2, imgdraw::GREEN);
    imgdraw::rect(&mut img, p.bounds.x, p.bounds.y, p.bounds.w, p.bounds.h, 2, imgdraw::CYAN);
    let r = p.preview;
    imgdraw::rect(&mut img, r.x, r.y, r.w, r.h, 1, imgdraw::YELLOW);
    let points = p.frames.iter().chain(p.copy_previous.iter()).chain(p.tools.iter()).chain(p.sizes.iter()).chain([&p.hex]);
    for &(x, y) in points {
        imgdraw::cross(&mut img, x, y, 8, imgdraw::MAGENTA);
    }
    img
}
