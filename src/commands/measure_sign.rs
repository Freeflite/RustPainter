// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! The last part of setup: measure the sign (`calib::grid`) so plans use its own texture
//! pixels and brush sizes from the first painting on, and on a PC that hasn't been
//! calibrated yet, calibrate it straight after (same F9).

use super::calibrate::calibrate_now;
use super::{report_stop, wait_for_f9};
use crate::calib::grid;
use crate::calib::probe::Probe;
use crate::game::controls::Controls;
use crate::game::driver::Driver;
use crate::game::guard;
use crate::game::layout::Layout;
use crate::game::setup_file::Setup;
use crate::out::say;
use crate::paint::texels;
use crate::pipeline;
use anyhow::Result;
use std::path::Path;

/// How far (screen px) a re-detected canvas edge may move and still be the same sign.
const NEAR: i32 = 4;

/// The same sign set up again (its canvas within a few pixels of last time) keeps what
/// was measured or learnt about it, and the canvas box lined up on its texels.
pub fn keep_known(dir: &Path, mut new: Setup) -> Setup {
    if let Ok(old) = Setup::load(dir) {
        let (a, b) = (old.canvas, new.canvas);
        let near = (a.x - b.x).abs() <= NEAR
            && (a.y - b.y).abs() <= NEAR
            && (a.x + a.w - b.x - b.w).abs() <= NEAR
            && (a.y + a.h - b.y - b.h).abs() <= NEAR;
        if near && (old.screen_w, old.screen_h) == (new.screen_w, new.screen_h) {
            if old.texel_px.is_some() {
                new.canvas = old.canvas;
            }
            new.texel_px = old.texel_px;
            new.size_scale = old.size_scale;
        }
    }
    new
}

/// Paints the test marks (after F9) and saves what they show with the setup.
pub fn measure(dir: &Path, mut setup: Setup) -> Result<()> {
    let first_run = !Path::new(pipeline::CALIBRATED_PROFILE).exists();
    say!("3. Now RustPainter measures this sign: it paints two thin lines and three dots (about 15 seconds).");
    if first_run {
        say!("   Then the one-time calibration step for this PC follows (about 2 more minutes): it paints the canvas");
        say!("   black with test marks, to learn how the game takes input.");
    }
    say!("   Your painting covers all the marks. Click into Rust, then press F9 (Esc skips this).");
    if !wait_for_f9() {
        if setup.is_measured() {
            say!("Skipped: keeping what was measured last time.");
        } else {
            say!("Skipped, so this sign isn't measured: marks may come out the wrong size and leave gaps. Set it up again to measure it.");
        }
        return Ok(());
    }
    let (prof, _) = pipeline::load_profile(None)?;
    let mut d = Driver::new(true).showing("measuring the sign", &setup);
    let mut ctl = Controls::new(Layout { controls: setup.controls }, prof.ui.clone());
    let probe = Probe::new(setup.canvas, (setup.screen_w, setup.screen_h));
    let result = d.check().and_then(|_| grid::run(&mut d, &mut ctl, &probe, &prof));
    d.release();
    // Done driving: takes the status panel down and unlocks (calibration has its own).
    drop(d);
    let m = match result {
        Ok(m) => m,
        Err(e) => return report_stop(e),
    };
    if let Some(g) = m.grid {
        setup.canvas = texels::snap(setup.canvas, &g);
        setup.texel_px = Some(g.pitch);
        let (w, h) = (setup.canvas.w as f32 / g.pitch, setup.canvas.h as f32 / g.pitch);
        say!("  The canvas is {w:.0} x {h:.0} texture pixels, {:.2} screen px each.", g.pitch);
    } else if setup.texel_px.is_none() {
        say!("  Its texture pixels are too fine to see on screen: the grid follows brush SIZE instead.");
    }
    for (size, width) in &m.dots {
        let texels = setup.texel_px.map(|t| format!(" ({:.1} texture pixels)", width / t)).unwrap_or_default();
        say!("  SIZE {size}: a dot {width:.1} px across{texels}");
    }
    match m.size_scale {
        Some(s) => setup.size_scale = Some(s),
        None => say!("  The dots didn't show clearly, so brush sizes come from calibration."),
    }
    setup.save(dir)?;
    say!("Saved the measurements with the setup.");
    if first_run {
        say!();
        say!("One-time calibration for this PC (about 2 minutes). {}", guard::stop_hint());
        calibrate_now(&setup, &prof, Path::new(pipeline::CALIBRATED_PROFILE), false)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::rect::ScreenRect;

    #[test]
    fn the_same_sign_keeps_what_was_measured() {
        let dir = std::env::temp_dir().join(format!("rp-keep-{}", std::process::id()));
        let r = |x, y, w, h| ScreenRect { x, y, w, h };
        let old = Setup { screen_w: 2560, screen_h: 1440, canvas: r(682, 434, 623, 461), controls: r(0, 0, 9, 9), texel_px: Some(2.4643), size_scale: Some(1.23), neon: None };
        old.save(&dir).unwrap();
        let fresh = |canvas| Setup { canvas, texel_px: None, size_scale: None, ..old.clone() };
        let again = keep_known(&dir, fresh(r(681, 434, 623, 462)));
        assert_eq!((again.canvas, again.texel_px, again.size_scale), (old.canvas, old.texel_px, old.size_scale));
        let other = keep_known(&dir, fresh(r(500, 300, 1035, 1038)));
        assert_eq!((other.texel_px, other.size_scale), (None, None));
        let _ = std::fs::remove_dir_all(dir);
    }
}
