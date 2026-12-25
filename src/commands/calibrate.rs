// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! `rustpainter calibrate`: paint test marks on the sign, measure them, and write the
//! PC's calibrated profile. The first setup on a PC runs it too (`calibrate_now`).

use crate::out::say;
use super::{report_stop, wait_for_f9};
use crate::calib::{self, output};
use crate::cli::CalibrateArgs;
use crate::game::controls::Controls;
use crate::game::driver::Driver;
use crate::game::guard;
use crate::game::layout::Layout;
use crate::game::setup_file::Setup;
use crate::game::view_check;
use crate::pipeline;
use anyhow::Result;
use rustpainter_core::profile::Profile;
use std::fs;
use std::path::Path;

const REPORT_DIR: &str = "calib";

pub fn run(a: CalibrateArgs) -> Result<()> {
    rustpainter_winio::init();
    let _lock = super::claim_lock()?;
    let setup = Setup::load(&a.setup)?;
    setup.check_screen()?;
    let base = match &a.profile {
        Some(p) => pipeline::load_profile(Some(p))?.0,
        None => pipeline::builtin_profile()?,
    };
    say!("Calibration paints the sign black, then white and yellow test marks, and measures them (about 2 minutes).");
    say!("  - Use a blank sign you don't mind; press CANCEL in Rust afterwards to throw the marks away.");
    say!("  - {}", guard::stop_hint());
    say!("In Rust: open the sign, press the camera button, then press F9 to start (Esc cancels).");
    if !wait_for_f9() {
        return Ok(());
    }
    view_check::warn_if_changed(&a.setup, &setup)?;
    calibrate_now(&setup, &base, &a.out, a.any_window).map(|_| ())
}

/// Calibrates on the set-up sign right away (F9 already pressed; the caller holds the
/// lock): paints the test marks, measures them and writes the profile to `out`. Returns
/// false when it was stopped part way (nothing written).
pub fn calibrate_now(setup: &Setup, base: &Profile, out: &Path, any_window: bool) -> Result<bool> {
    let mut d = Driver::new(!any_window).showing("calibrating this PC (about 2 minutes)", setup);
    let mut ctl = Controls::new(Layout { controls: setup.controls }, base.ui.clone());
    let result = d.check().and_then(|_| calib::run(&mut d, &mut ctl, setup.canvas, (setup.screen_w, setup.screen_h), base.brush.spacing));
    d.release();
    let (cal, snap) = match result {
        Ok(r) => r,
        Err(e) => return report_stop(e).map(|_| false),
    };

    let prof = output::apply(base, &cal);
    output::write_profile(&prof, out)?;
    fs::create_dir_all(REPORT_DIR)?;
    fs::write(Path::new(REPORT_DIR).join("report.txt"), cal.lines.join("\n") + "\n")?;
    output::annotate(&snap, &cal).save(Path::new(REPORT_DIR).join("canvas.png"))?;

    say!();
    say!("Wrote {} (report and annotated canvas in {REPORT_DIR}/).", out.display());
    say!(
        "  brush radius = SIZE x {:.3} {:+.2} px; waits: {:.0} ms between strokes, {:.0} ms per corner",
        cal.size.scale, cal.size.offset, cal.edge_ms, cal.vertex_ms
    );
    say!("The test marks aren't kept unless you press SAVE CHANGES: painting covers them, or CANCEL in Rust throws them away.");
    Ok(true)
}
