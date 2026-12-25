// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! Runs set-up, calibration and painting on a worker thread (they wait for F9 and drive
//! the game), collects what they report, and remembers where a stopped paint can resume.

use eframe::egui;
use crate::cli::{CalibrateArgs, SetupArgs};
use crate::commands::paint::{paint_plan, Outcome, PaintJob};
use crate::commands::{self, calibrate, setup};
use crate::game::setup_file::Setup;
use crate::out::{self, Event, ProgressInfo};
use crate::paint::Position;
use crate::pipeline::Planned;
use crate::sign::Sign;
use crate::neon::job::{paint_neon, NeonJob, NeonOutcome};
use crate::neon::paint::NeonPosition;
use crate::neon::planning::{self as neon_planning, NeonPlanned};
use rustpainter_core::estimate;
use rustpainter_core::profile::Profile;
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Setup,
    Calibrate,
    Paint,
}

/// A plan being painted (or stopped part way).
#[derive(Clone)]
pub struct PaintRun {
    pub planned: Arc<Planned>,
    pub prof: Arc<Profile>,
    /// Id of the preview it was planned as (the window may show a newer one since).
    pub plan_id: u64,
    /// Estimated seconds of painting left from `from`.
    pub left_secs: f64,
    pub sign: Sign,
    pub image_name: String,
    pub from: Position,
    /// How far along `from` is (0..1), for the Resume button.
    pub fraction: f64,
}

/// A neon plan being painted (or stopped part way).
#[derive(Clone)]
pub struct NeonRun {
    pub planned: Arc<NeonPlanned>,
    pub prof: Arc<Profile>,
    /// Estimated seconds of painting left from `from`.
    pub left_secs: f64,
    pub sign: Sign,
    pub from: NeonPosition,
    /// How far along `from` is (0..1), for the Resume button.
    pub fraction: f64,
}

enum Finished {
    Plain(Result<(), String>),
    Paint(Result<Outcome, String>),
    Neon(Result<NeonOutcome, String>),
}

pub struct Jobs {
    events: Receiver<Event>,
    done_tx: Sender<Finished>,
    done_rx: Receiver<Finished>,
    pub running: Option<Kind>,
    pub log: Vec<String>,
    pub progress: Option<ProgressInfo>,
    pub paused: Option<String>,
    /// Painting stopped part way: this continues it.
    pub resume: Option<PaintRun>,
    current: Option<PaintRun>,
    /// The same for neon signs.
    pub neon_resume: Option<NeonRun>,
    neon_current: Option<NeonRun>,
}

impl Jobs {
    /// Takes over the game flows' output (they report here instead of the terminal).
    pub fn new(ctx: &egui::Context) -> Self {
        let (tx, events) = channel();
        let ctx = ctx.clone();
        out::set_sink(move |e| {
            let _ = tx.send(e);
            ctx.request_repaint();
        });
        let (done_tx, done_rx) = channel();
        Jobs { events, done_tx, done_rx, running: None, log: Vec::new(), progress: None, paused: None, resume: None, current: None, neon_resume: None, neon_current: None }
    }

    pub fn stop(&self) {
        out::request_stop();
    }

    fn begin(&mut self, kind: Kind, ctx: &egui::Context) -> Sender<Finished> {
        out::clear_stop();
        self.running = Some(kind);
        self.log.clear();
        self.progress = None;
        self.paused = None;
        ctx.request_repaint();
        self.done_tx.clone()
    }

    pub fn start_setup(&mut self, sign: &Sign, ctx: &egui::Context) {
        let tx = self.begin(Kind::Setup, ctx);
        let args = SetupArgs { dir: sign.setup.clone(), auto: false, canvas: None, controls: None, now: false, image: None };
        spawn(ctx, move || tx.send(Finished::Plain(setup::run(args).map_err(|e| format!("{e:#}")))));
    }

    pub fn start_calibrate(&mut self, sign: &Sign, ctx: &egui::Context) {
        let tx = self.begin(Kind::Calibrate, ctx);
        let args = CalibrateArgs { setup: sign.setup.clone(), profile: None, out: sign.profile.clone(), any_window: false };
        spawn(ctx, move || tx.send(Finished::Plain(calibrate::run(args).map_err(|e| format!("{e:#}")))));
    }

    pub fn start_paint(&mut self, run: PaintRun, ctx: &egui::Context) {
        let tx = self.begin(Kind::Paint, ctx);
        self.current = Some(run.clone());
        spawn(ctx, move || {
            let result = paint_in_game(&run).map_err(|e| format!("{e:#}"));
            tx.send(Finished::Paint(result))
        });
    }

    pub fn start_neon_paint(&mut self, run: NeonRun, ctx: &egui::Context) {
        let tx = self.begin(Kind::Paint, ctx);
        self.neon_current = Some(run.clone());
        spawn(ctx, move || {
            let result = neon_in_game(&run).map_err(|e| format!("{e:#}"));
            tx.send(Finished::Neon(result))
        });
    }

    /// Takes in what the worker reported. Returns the kind of job that just finished.
    pub fn poll(&mut self) -> Option<Kind> {
        while let Ok(e) = self.events.try_recv() {
            match e {
                Event::Line(l) => self.log.extend(l.trim_start_matches('\n').lines().map(str::to_string)),
                Event::Progress(p) => self.progress = Some(p),
                Event::Paused(msg) => self.paused = Some(msg),
                Event::Resumed => self.paused = None,
            }
        }
        let finished = self.done_rx.try_recv().ok()?;
        let kind = self.running.take();
        self.paused = None;
        match finished {
            Finished::Plain(Err(e)) | Finished::Paint(Err(e)) | Finished::Neon(Err(e)) => self.log.push(format!("Error: {e}")),
            Finished::Plain(Ok(())) => {}
            Finished::Neon(Ok(outcome)) => {
                let run = self.neon_current.take();
                match outcome {
                    NeonOutcome::Done => self.neon_resume = None,
                    NeonOutcome::Cancelled => {}
                    NeonOutcome::Stopped(at) => {
                        let fraction = self.progress.map_or(0.0, |p| p.fraction);
                        self.neon_resume = run.map(|r| {
                            let left_secs = neon_planning::remaining(&r.planned, &r.prof, at);
                            NeonRun { from: at, fraction: fraction.max(r.fraction), left_secs, ..r }
                        });
                    }
                }
            }
            Finished::Paint(Ok(outcome)) => {
                let run = self.current.take();
                match outcome {
                    Outcome::Done => self.resume = None,
                    Outcome::Cancelled => {}
                    Outcome::Stopped(at) => {
                        let fraction = self.progress.map_or(0.0, |p| p.fraction);
                        self.resume = run.map(|r| {
                            let left_secs = estimate::remaining(&r.planned.plan, &r.prof.timing, at.step, at.stroke);
                            PaintRun { from: at, fraction: fraction.max(r.fraction), left_secs, ..r }
                        });
                    }
                }
            }
        }
        kind
    }
}

fn spawn(ctx: &egui::Context, f: impl FnOnce() -> Result<(), std::sync::mpsc::SendError<Finished>> + Send + 'static) {
    let ctx = ctx.clone();
    std::thread::spawn(move || {
        let _ = f();
        ctx.request_repaint();
    });
}

fn paint_in_game(run: &PaintRun) -> anyhow::Result<Outcome> {
    rustpainter_winio::init();
    let _lock = commands::claim_lock()?;
    let setup = Setup::load(&run.sign.setup)?;
    setup.check_screen()?;
    let out = PathBuf::from("out");
    paint_plan(&PaintJob {
        setup_dir: &run.sign.setup,
        setup: &setup,
        prof: &run.prof,
        plan: &run.planned.plan,
        from: run.from,
        any_window: false,
        out: &out,
    })
}

fn neon_in_game(run: &NeonRun) -> anyhow::Result<NeonOutcome> {
    rustpainter_winio::init();
    let _lock = commands::claim_lock()?;
    let setup = Setup::load(&run.sign.setup)?;
    setup.check_screen()?;
    let out = PathBuf::from("out");
    paint_neon(&NeonJob {
        setup_dir: &run.sign.setup,
        setup: &setup,
        prof: &run.prof,
        planned: &run.planned,
        from: run.from,
        any_window: false,
        out: &out,
    })
}
