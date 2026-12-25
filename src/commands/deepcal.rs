// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! `rustpainter deepcal`: paint the deep-calibration sheets (see `crate::deepcal`), or
//! with --dry-run just write the program, a drawing of each sheet and the time it takes,
//! or with --analyze work out what the painted sheets show.

use super::{report_stop, wait_for_f9};
use crate::calib::probe::Probe;
use crate::cli::DeepcalArgs;
use crate::deepcal::capture::{estimate_secs, Outcome, Rig, Waits};
use crate::deepcal::families::{self, Ctx};
use crate::deepcal::preview;
use crate::deepcal::spec::Sheet;
use crate::deepcal::store::Store;
use crate::game::controls::Controls;
use crate::game::driver::Driver;
use crate::game::guard;
use crate::game::layout::Layout;
use crate::game::setup_file::Setup;
use crate::game::view_check;
use crate::out::say;
use crate::pipeline::{self, ProfileSource};
use crate::report::fmt_dur;
use anyhow::{bail, Result};
use std::fs;

pub fn run(a: DeepcalArgs) -> Result<()> {
    if a.analyze {
        return analyze(&a);
    }
    let setup = Setup::load(&a.setup)?;
    let (prof, source) = pipeline::load_profile(Some(&a.profile))?;
    if source == ProfileSource::Builtin {
        bail!("deep calibration needs a calibrated profile: run `rustpainter calibrate` first");
    }
    let c = setup.canvas;
    let brush = prof.brush.clone();
    let size_for = move |r: f32| brush.size_for_radius(r);
    let ctx = Ctx { w: c.w, h: c.h, spacing: prof.brush.spacing, size_for: Box::new(size_for.clone()) };
    let store = Store::new(&a.out.clone().unwrap_or_else(|| a.setup.join("deepcal")));
    let program = store.program([c.w, c.h], || families::program(&ctx))?;
    let waits = Waits::from(&prof.timing);
    let est = |s: &Sheet| estimate_secs(s, c.w, c.h, &waits, &size_for, prof.brush.spacing);
    let chosen: Vec<usize> =
        (0..program.len()).filter(|i| a.sheets.is_empty() || a.sheets.contains(&(i + 1))).filter(|&i| a.again || !store.is_done(i, &program[i])).collect();
    let total: f32 = chosen.iter().map(|&i| est(&program[i])).sum();
    let strokes: usize = chosen.iter().map(|&i| program[i].strokes()).sum();

    if a.dry_run {
        for (i, s) in program.iter().enumerate() {
            let dir = store.sheet_dir(i, s);
            fs::create_dir_all(&dir)?;
            preview::draw(s, c.w, c.h).save(dir.join("layout.png"))?;
            let done = if store.is_done(i, s) { " (done)" } else { "" };
            say!("Sheet {:2} {:<24} {:4} tests {:5} strokes  about {:>7}{done}", i + 1, s.name, s.tests.len(), s.strokes(), fmt_dur(est(s) as f64));
        }
        say!("{} sheets to paint, {strokes} strokes, about {}.", chosen.len(), fmt_dur(total as f64));
        say!("Program and a drawing of each sheet (layout.png) are in {}.", store.dir.display());
        return Ok(());
    }
    if chosen.is_empty() {
        say!("Every sheet is already painted (in {}). Use --again to paint them again.", store.dir.display());
        return Ok(());
    }

    rustpainter_winio::init();
    let _lock = super::claim_lock()?;
    setup.check_screen()?;
    say!("Deep calibration: {} sheets of test marks, {strokes} strokes, about {}.", chosen.len(), fmt_dur(total as f64));
    say!("  - Each sheet starts by painting the whole canvas, so use a blank sign you don't need; press CANCEL in Rust afterwards.");
    say!("  - {} The next run carries on from the sheet that was stopped.", guard::stop_hint());
    say!("  - If another window takes the focus, it pauses: click back into Rust (not on the canvas) and press F9.");
    say!("In Rust: open the sign, press the camera button, then press F9 to start (Esc cancels).");
    if !wait_for_f9() {
        return Ok(());
    }
    view_check::warn_if_changed(&a.setup, &setup)?;

    let mut d = Driver::new(!a.any_window).pausing().showing("running deep calibration", &setup);
    let mut ctl = Controls::new(Layout { controls: setup.controls }, prof.ui.clone());
    let probe = Probe::new(c, (setup.screen_w, setup.screen_h));
    if let Err(e) = d.check() {
        return report_stop(e);
    }
    let mut rig = Rig::new(&mut d, &mut ctl, &probe, waits, &size_for, prof.brush.spacing);
    for (n, &i) in chosen.iter().enumerate() {
        let sheet = &program[i];
        rig.d.doing(&format!("running deep calibration: sheet {} of {}", n + 1, chosen.len()));
        loop {
            say!("Sheet {} ({}/{}): {} tests, about {}. {}", i + 1, n + 1, chosen.len(), sheet.tests.len(), fmt_dur(est(sheet) as f64), sheet.about);
            match rig.sheet(sheet, &store.sheet_dir(i, sheet)) {
                Ok(Outcome::Done(log)) => {
                    say!("  done in {}", fmt_dur(log.seconds as f64));
                    store.save_log(i, sheet, &log)?;
                    break;
                }
                Ok(Outcome::Redo) => say!("  interrupted: painting this sheet again from a clean canvas"),
                Err(e) => {
                    rig.d.release();
                    return report_stop(e);
                }
            }
        }
    }
    rig.d.release();
    say!("All sheets painted. Screenshots are in {}. Press CANCEL in Rust to discard the marks.", store.dir.display());
    Ok(())
}

/// Reads the painted sheets and writes what they show.
fn analyze(a: &DeepcalArgs) -> Result<()> {
    let store = Store::new(&a.out.clone().unwrap_or_else(|| a.setup.join("deepcal")));
    let program = store.saved()?;
    let out = store.dir.join("analysis");
    let t = std::time::Instant::now();
    let m = crate::deepcal::analyze::run(&store, &program, &out)?;
    say!("Read {} of {} sheets in {:.1}s.", m.sheets.len(), program.len(), t.elapsed().as_secs_f32());
    say!("Report: {}", out.join("report.txt").display());
    Ok(())
}
