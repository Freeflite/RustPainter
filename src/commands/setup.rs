// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! `rustpainter setup`: screenshot the sign editor, let the user box the canvas and the
//! controls, save where everything is, then measure the sign (`measure_sign`).

use crate::out::say;
use super::{measure_sign, neon_setup, wait_for_f9};
use crate::cli::{parse_rect, SetupArgs};
use crate::game::{canvas_detect, canvas_find, neon_panel};
use crate::game::layout::Layout;
use crate::game::rect::ScreenRect;
use crate::game::setup_file::{Setup, CHECK_FILE, SCREEN_FILE};
use crate::imgdraw;
use crate::pipeline::{self, ProfileSource};
use std::path::Path;
use anyhow::{anyhow, bail, Context, Result};
use image::RgbImage;
use rustpainter_picker::{pick_regions, Marker, Outcome, Rect, Step};
use rustpainter_winio::capture;

/// Said at the start of a PC's first setup.
const FIRST_RUN: &str = "First run on this PC: this setup includes a one-time calibration step (about 2 more \
                             minutes) so painting works properly here.";

const STEPS: [Step; 2] = [
    Step {
        title: "Drag a box around the CANVAS",
        hint: "The area you paint on; a little of the frame is fine. Double-click inside the box to confirm.",
    },
    Step {
        title: "Drag a box around the CONTROLS",
        hint: "From the top of TOOLS down to the bottom of the colour picker. Double-click inside to confirm.",
    },
];

pub fn run(a: SetupArgs) -> Result<()> {
    rustpainter_winio::init();
    let _lock = super::claim_lock()?;
    let controls_arg = controls_arg(&a)?;
    if a.canvas.is_some() && controls_arg.is_none() {
        bail!("--canvas needs --controls (a box, or \"keep\")");
    }
    if a.image.is_none() && !Path::new(pipeline::CALIBRATED_PROFILE).exists() {
        say!("{FIRST_RUN}");
        say!();
    }
    if !a.now && a.image.is_none() {
        say!("1. In Rust, open the sign you want to paint and press the camera button (reset view).");
        say!("   Use UI scale 1.0 in Rust's options.");
        say!("2. With Rust in front, press F9 to take the screenshot (Esc cancels).");
        if !wait_for_f9() {
            return Ok(());
        }
    }
    let shot = match &a.image {
        Some(p) => image::open(p).with_context(|| format!("opening {}", p.display()))?.to_rgb8(),
        None => capture::capture_screen()?,
    };
    // The neon editor finds everything itself; boxes drawn by hand are for regular signs.
    if a.canvas.is_none() {
        if let Some(panel) = neon_panel::detect(&shot) {
            return neon_setup::run(&a.dir, &shot, panel, a.image.is_none());
        }
    }
    let (rough, controls) = if let Some((x, y, w, h)) = a.canvas {
        (ScreenRect { x, y, w, h }, controls_arg.expect("checked above"))
    } else if a.auto {
        let controls = match controls_arg {
            Some(c) => c,
            None => Setup::load(&a.dir).context("--auto keeps the controls box from the last setup; run plain `setup` once first")?.controls,
        };
        let found = canvas_find::find(&shot, controls)
            .context("couldn't find the canvas on screen; run plain `rustpainter setup` and drag the boxes instead")?;
        (found, controls)
    } else {
        match pick(&shot)? {
            Some(boxes) => boxes,
            None => {
                say!("Cancelled; nothing saved.");
                return Ok(());
            }
        }
    };
    let canvas = canvas_detect::refine(&shot, rough).unwrap_or(rough);
    if runs_off_screen(canvas, shot.height()) {
        bail!("{OFF_SCREEN}");
    }
    let setup = Setup { screen_w: shot.width(), screen_h: shot.height(), canvas, controls, texel_px: None, size_scale: None, neon: None };
    let setup = measure_sign::keep_known(&a.dir, setup);
    setup.save(&a.dir)?;
    shot.save(a.dir.join(SCREEN_FILE))?;
    check_image(&shot, &setup, rough).save(a.dir.join(CHECK_FILE))?;

    let snapped = if canvas == rough { "as drawn" } else { "snapped to the canvas edge" };
    say!("Saved {}:", a.dir.display());
    say!("  canvas   {}x{} at ({}, {}), {snapped}", canvas.w, canvas.h, canvas.x, canvas.y);
    say!("  controls {}x{} at ({}, {})", setup.controls.w, setup.controls.h, setup.controls.x, setup.controls.y);
    say!("Check {} by eye.", a.dir.join(CHECK_FILE).display());
    if a.image.is_none() {
        measure_sign::measure(&a.dir, setup)?;
    }
    match pipeline::load_profile(None)?.1 {
        ProfileSource::Builtin => say!("Next: `rustpainter calibrate` (once per PC), then `rustpainter paint <image>`."),
        _ => say!("Next: `rustpainter paint <image>`."),
    }
    Ok(())
}

/// Said when the canvas reaches the top or bottom of the screen.
const OFF_SCREEN: &str = "The sign runs off the screen, so part of it can't be painted (and the top toolbar's \
                          buttons would sit over it). Banners do this in the camera-button view: scroll the mouse \
                          wheel out over the sign until all of it shows with a gap above and below, then set up \
                          again. Paint from that same view; if you close the sign, press the camera button and \
                          scroll out the same number of steps. Nothing was saved.";
/// A canvas this close (share of the screen height) to the top or bottom edge is cut
/// off, or under the toolbar. The square canvas, the tallest regular sign, keeps about
/// 9% clear above and 15% below in the camera view.
const EDGE_PERCENT: i32 = 4;

fn runs_off_screen(canvas: ScreenRect, screen_h: u32) -> bool {
    let margin = screen_h as i32 * EDGE_PERCENT / 100;
    canvas.y < margin || canvas.y + canvas.h > screen_h as i32 - margin
}

/// The controls box from --controls: a box, "keep" (the existing setup's), or none.
fn controls_arg(a: &SetupArgs) -> Result<Option<ScreenRect>> {
    Ok(match a.controls.as_deref() {
        None => None,
        Some("keep") => Some(Setup::load(&a.dir)?.controls),
        Some(s) => {
            let (x, y, w, h) = parse_rect(s).map_err(|e| anyhow!("--controls: {e}"))?;
            Some(ScreenRect { x, y, w, h })
        }
    })
}

/// Lets the user draw the canvas and controls boxes on the screenshot.
fn pick(shot: &RgbImage) -> Result<Option<(ScreenRect, ScreenRect)>> {
    let review = |boxes: &[Rect]| review_markers(shot, boxes);
    Ok(match pick_regions(shot, &STEPS, &review)? {
        Outcome::Confirmed(b) => Some((b[0].into(), b[1].into())),
        Outcome::Cancelled => None,
    })
}

/// Canvas corners (after snapping to the edge) and every click target.
fn review_markers(shot: &RgbImage, boxes: &[Rect]) -> Vec<Marker> {
    let mut out = Vec::new();
    if let Some(&b) = boxes.first() {
        let rough: ScreenRect = b.into();
        let c = canvas_detect::refine(shot, rough).unwrap_or(rough);
        for (fx, fy) in [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)] {
            let (x, y) = c.at(fx, fy);
            out.push(Marker { x, y, label: "canvas".into() });
        }
    }
    if let Some(&b) = boxes.get(1) {
        let layout = Layout { controls: b.into() };
        out.extend(layout.markers().into_iter().map(|((x, y), l)| Marker { x, y, label: l.into() }));
    }
    out
}

/// The screenshot with the boxes and click targets drawn on it.
fn check_image(shot: &RgbImage, s: &Setup, rough: ScreenRect) -> RgbImage {
    let mut img = shot.clone();
    imgdraw::rect(&mut img, rough.x, rough.y, rough.w, rough.h, 1, imgdraw::YELLOW);
    imgdraw::rect(&mut img, s.canvas.x, s.canvas.y, s.canvas.w, s.canvas.h, 2, imgdraw::GREEN);
    imgdraw::rect(&mut img, s.controls.x, s.controls.y, s.controls.w, s.controls.h, 2, imgdraw::CYAN);
    for ((x, y), _) in (Layout { controls: s.controls }).markers() {
        imgdraw::cross(&mut img, x, y, 8, imgdraw::MAGENTA);
    }
    img
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_banner_in_the_camera_view_runs_off_screen() {
        let r = |x, y, w, h| ScreenRect { x, y, w, h };
        // The stand banner as the camera button shows it, then zoomed out (2000 x 1127).
        assert!(runs_off_screen(r(638, 2, 272, 928), 1127));
        assert!(!runs_off_screen(r(657, 132, 167, 674), 1127));
        // The square canvas from the README on 2560 x 1440 is fine.
        assert!(!runs_off_screen(r(445, 125, 1090, 1090), 1440));
    }
}
