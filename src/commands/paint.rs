// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! `rustpainter paint`: plan an image, show the estimate, then paint it in the game.

use super::{report_stop, wait_for_f9};
use crate::cli::PaintArgs;
use crate::game::controls::Controls;
use crate::game::driver::Driver;
use crate::game::guard;
use crate::game::layout::Layout;
use crate::game::setup_file::Setup;
use crate::game::view_check;
use crate::out::say;
use crate::paint::{self, mapping::CanvasMap, Position};
use crate::pipeline::{self, ProfileSource};
use crate::report::{self, fmt_dur, SummaryInput};
use anyhow::{bail, Result};
use rustpainter_core::estimate;
use rustpainter_core::planner::Plan;
use rustpainter_core::profile::Profile;
use std::fs;
use std::path::Path;
use std::time::Instant;

const LOG_FILE: &str = "paint_log.txt";

pub fn run(a: PaintArgs) -> Result<()> {
    rustpainter_winio::init();
    let _lock = super::claim_lock()?;
    let setup = Setup::load(&a.setup)?;
    setup.check_screen()?;
    if setup.neon.is_some() {
        return super::neon_cmd::paint(&a.image, &a.opts, &a.neon, &a.setup, &setup, &a.out, a.any_window);
    }
    let (mut prof, source) = pipeline::load_profile(a.opts.profile.as_deref())?;
    if source == ProfileSource::Builtin {
        bail!("this PC isn't calibrated yet: run `rustpainter setup` (the first setup calibrates) or `rustpainter calibrate`, or pass --profile");
    }
    pipeline::fit_to_setup(&mut prof, &setup);
    pipeline::apply_detail(&mut prof, a.opts.detail);
    let outcome = crate::auto::plan(&pipeline::open_image(&a.image)?, &prof, &a.opts)?;
    if let Some(note) = outcome.note() {
        say!("{note}");
    }
    let (planned, prof) = (outcome.planned, outcome.prof);
    let fidelity = report::write_outputs(&planned, &a.out, &prof.brush)?;
    let (text, _) = report::summary(&SummaryInput {
        image: &a.image,
        prof: &prof,
        source: &source,
        planned: &planned,
        fidelity: &fidelity,
        spill: a.opts.spill,
        out: &a.out,
    });
    print!("{text}");
    say!();
    say!("Ready to paint. Preview: {}", a.out.join("compare.png").display());

    let from = a.from.map(|(step, stroke)| Position { step, stroke }).unwrap_or_default();
    let job = PaintJob { setup_dir: &a.setup, setup: &setup, prof: &prof, plan: &planned.plan, from, any_window: a.any_window, out: &a.out };
    if let Outcome::Stopped(at) = paint_plan(&job)? {
        say!("To continue where it stopped, run the same command with --from {}:{}", at.step, at.stroke);
    }
    Ok(())
}

/// A plan ready to paint on a set-up sign.
pub struct PaintJob<'a> {
    pub setup_dir: &'a Path,
    pub setup: &'a Setup,
    pub prof: &'a Profile,
    pub plan: &'a Plan,
    pub from: Position,
    pub any_window: bool,
    /// Where paint_log.txt goes.
    pub out: &'a Path,
}

pub enum Outcome {
    Done,
    /// Cancelled before painting began.
    Cancelled,
    /// Stopped part way; painting can go on from here.
    Stopped(Position),
}

/// Waits for F9, then paints the plan (the caller holds the lock and checked the screen).
pub fn paint_plan(j: &PaintJob) -> Result<Outcome> {
    let left = fmt_dur(estimate::remaining(j.plan, &j.prof.timing, j.from.step, j.from.stroke));
    match j.from {
        Position { step: 0, stroke: 0 } => say!("About {left} of painting."),
        Position { step, stroke } => say!("Carrying on from step {step}, stroke {stroke}: about {left} left."),
    }
    if !j.setup.is_measured() {
        say!("Warning: this sign was never measured, so marks may come out the wrong size and leave gaps. To fix that, press Esc and set the sign up again.");
    }
    say!("In Rust: open the sign, press the camera button, then press F9 to start (Esc cancels).");
    say!("{}", guard::stop_hint());
    if !wait_for_f9() {
        return Ok(Outcome::Cancelled);
    }
    view_check::warn_if_changed(j.setup_dir, j.setup)?;

    let mut d = Driver::new(!j.any_window).pausing().showing("painting", j.setup);
    let mut ctl = Controls::new(Layout { controls: j.setup.controls }, j.prof.ui.clone());
    let map = CanvasMap::new(j.setup.canvas, j.plan.width, j.plan.height);
    if let Err(e) = d.check() {
        report_stop(e)?;
        return Ok(Outcome::Stopped(j.from));
    }
    let mut log = Vec::new();
    let started = Instant::now();
    let result = paint::paint(j.plan, j.prof, &map, &mut d, &mut ctl, j.from, &mut log);
    d.release();
    let spent = fmt_dur(started.elapsed().as_secs_f64());
    log.push(match &result {
        Ok(_) => format!("Finished: this part took {spent}, pauses included (estimated {left})."),
        Err(i) => format!("Stopped at step {}, stroke {}: this part took {spent}.", i.at.step, i.at.stroke),
    });
    write_log(j.out, j.from, &log)?;
    match result {
        Ok(secs) => {
            say!("Done in {}.", fmt_dur(secs));
            d.doing("checking the painting");
            if let Err(e) = paint::check::check(&mut d, j.setup, j.setup_dir, j.plan, j.prof, j.out) {
                say!("Couldn't check the sign against the preview: {e:#}");
            }
            say!("Check the sign, then press SAVE CHANGES in Rust.");
            Ok(Outcome::Done)
        }
        Err(i) => {
            if let Err(e) = report_stop(i.error) {
                say!("\nError: {e:#}");
            }
            say!("What was set at each step is in {}.", j.out.join(LOG_FILE).display());
            Ok(Outcome::Stopped(i.at))
        }
    }
}

/// Writes the paint log. A paint carried on from where one stopped adds to the log, so
/// it keeps every part and how long each took.
fn write_log(out: &Path, from: Position, log: &[String]) -> Result<()> {
    fs::create_dir_all(out)?;
    let path = out.join(LOG_FILE);
    let mut text = match from {
        Position { step: 0, stroke: 0 } => String::new(),
        Position { step, stroke } => {
            let before = fs::read_to_string(&path).unwrap_or_default();
            format!("{before}--- carried on from step {step}, stroke {stroke} ---\n")
        }
    };
    text += &(log.join("\n") + "\n");
    fs::write(path, text)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_carried_on_paint_adds_to_the_log() {
        let dir = std::env::temp_dir().join(format!("rp-log-{}", std::process::id()));
        write_log(&dir, Position::default(), &["step 0: a".into(), "Stopped at step 1, stroke 4".into()]).unwrap();
        write_log(&dir, Position { step: 1, stroke: 4 }, &["step 1: b".into()]).unwrap();
        let text = fs::read_to_string(dir.join(LOG_FILE)).unwrap();
        assert_eq!(text, "step 0: a\nStopped at step 1, stroke 4\n--- carried on from step 1, stroke 4 ---\nstep 1: b\n");
        write_log(&dir, Position::default(), &["fresh".into()]).unwrap();
        assert_eq!(fs::read_to_string(dir.join(LOG_FILE)).unwrap(), "fresh\n");
        let _ = fs::remove_dir_all(dir);
    }
}
