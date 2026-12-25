// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! A neon paint run: waits for F9, paints the plan frame by frame, logs what it set,
//! and keeps a full-size capture of the finished sign to check.

use super::controls::NeonControls;
use super::paint::{self, NeonPosition};
use super::planning::{self, NeonPlanned};
use crate::commands::{report_stop, wait_for_f9};
use crate::game::driver::Driver;
use crate::game::guard;
use crate::game::setup_file::Setup;
use crate::game::view_check;
use crate::out::say;
use crate::report::fmt_dur;
use anyhow::{Context, Result};
use rustpainter_core::profile::Profile;
use rustpainter_winio::capture;
use std::fs;
use std::path::Path;
use std::time::Instant;

const LOG_FILE: &str = "neon_log.txt";
/// The finished sign, captured at full size.
const PAINTED_FILE: &str = "neon_painted.png";

pub struct NeonJob<'a> {
    pub setup_dir: &'a Path,
    pub setup: &'a Setup,
    pub prof: &'a Profile,
    pub planned: &'a NeonPlanned,
    pub from: NeonPosition,
    pub any_window: bool,
    /// Where the log and the capture go.
    pub out: &'a Path,
}

pub enum NeonOutcome {
    Done,
    /// Cancelled before painting began.
    Cancelled,
    /// Stopped part way; painting can go on from here.
    Stopped(NeonPosition),
}

/// Waits for F9, then paints (the caller holds the one-at-a-time lock).
pub fn paint_neon(j: &NeonJob) -> Result<NeonOutcome> {
    let neon = j.setup.neon.as_ref().context("the sign set up isn't a neon sign; set up again at the neon sign")?;
    let left = fmt_dur(planning::remaining(j.planned, j.prof, j.from));
    let frames = j.planned.plan.frames.len();
    match j.from {
        NeonPosition { frame: 0, step: 0, stroke: 0 } => say!("About {left} of painting ({frames} frame{}).", if frames == 1 { "" } else { "s" }),
        p => say!("Carrying on from frame {}, step {}, stroke {}: about {left} left.", p.frame + 1, p.step, p.stroke),
    }
    say!("In Rust: open the neon sign, press the camera button, then press F9 to start (Esc cancels).");
    say!("Start on a blank sign: old paint stays wherever the new picture is dark.");
    say!("{}", guard::stop_hint());
    if !wait_for_f9() {
        return Ok(NeonOutcome::Cancelled);
    }
    view_check::warn_if_changed(j.setup_dir, j.setup)?;

    let mut d = Driver::new(!j.any_window).pausing().showing("painting the neon sign", j.setup);
    let mut ctl = NeonControls::new(neon.panel.clone(), j.prof.ui.clone());
    if let Err(e) = d.check() {
        report_stop(e)?;
        return Ok(NeonOutcome::Stopped(j.from));
    }
    let mut log = Vec::new();
    let started = Instant::now();
    fs::create_dir_all(j.out)?;
    let look = paint::Look { out: j.out, screen: (j.setup.screen_w, j.setup.screen_h) };
    let result = paint::paint(&j.planned.plan, j.prof, &j.planned.grid, &mut d, &mut ctl, j.from, &look, &mut log);
    d.release();
    let spent = fmt_dur(started.elapsed().as_secs_f64());
    log.push(match &result {
        Ok(_) => format!("Finished: this part took {spent}, pauses included (estimated {left})."),
        Err(i) => format!("Stopped at frame {}, step {}, stroke {}: this part took {spent}.", i.at.frame + 1, i.at.step, i.at.stroke),
    });
    write_log(j.out, j.from, &log)?;
    match result {
        Ok(secs) => {
            say!("Done in {}.", fmt_dur(secs));
            keep_capture(j.setup, j.out);
            say!("Check the sign (each frame), then press SAVE CHANGES in Rust.");
            Ok(NeonOutcome::Done)
        }
        Err(i) => {
            if let Err(e) = report_stop(i.error) {
                say!("\nError: {e:#}");
            }
            say!("What was set at each step is in {}.", j.out.join(LOG_FILE).display());
            Ok(NeonOutcome::Stopped(i.at))
        }
    }
}

/// Saves the sign as it looks now (the last frame painted), for checking at full size.
fn keep_capture(setup: &Setup, out: &Path) {
    let c = setup.canvas;
    let saved = capture::capture_rect(c.x, c.y, c.w as u32, c.h as u32).and_then(|img| Ok(img.save(out.join(PAINTED_FILE))?));
    if let Err(e) = saved {
        say!("Couldn't keep a picture of the sign: {e:#}");
    }
}

/// Writes the log; a run carried on from where one stopped adds to it.
fn write_log(out: &Path, from: NeonPosition, log: &[String]) -> Result<()> {
    fs::create_dir_all(out)?;
    let path = out.join(LOG_FILE);
    let mut text = String::new();
    if !from.is_start() {
        text = fs::read_to_string(&path).unwrap_or_default();
        text += &format!("--- carried on from frame {}, step {}, stroke {} ---\n", from.frame + 1, from.step, from.stroke);
    }
    text += &(log.join("\n") + "\n");
    fs::write(path, text)?;
    Ok(())
}
