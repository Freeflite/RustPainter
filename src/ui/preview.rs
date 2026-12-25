// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! Plans in the background so the window stays responsive: one plan at a time, and if
//! the settings change meanwhile, only the newest request runs next.

use eframe::egui;
use crate::auto;
use crate::cli::PlanOpts;
use crate::pipeline::Planned;
use egui::ColorImage;
use image::RgbImage;
use rustpainter_core::estimate;
use rustpainter_core::profile::Profile;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;

pub struct Request {
    /// Counts up with every request, so a finished plan can be matched to its settings.
    pub id: u64,
    pub image: Arc<RgbImage>,
    /// The sign's profile, already fitted to its canvas and detail (style options are
    /// applied when planning).
    pub prof: Profile,
    pub opts: PlanOpts,
}

/// A finished plan and everything the window shows about it.
pub struct Preview {
    /// The id of the request this plan answers.
    pub id: u64,
    pub planned: Arc<Planned>,
    pub prof: Arc<Profile>,
    pub painted: ColorImage,
    pub target: ColorImage,
    pub fitted: ColorImage,
    pub est_secs: f64,
    pub colors: usize,
    /// Mean Oklab difference from the source (lower is closer).
    pub error: f32,
    /// With the Auto style: which style it picked and what the others would have taken.
    pub auto: Option<String>,
}

pub struct Previewer {
    tx: Sender<Result<Preview, String>>,
    rx: Receiver<Result<Preview, String>>,
    busy: bool,
    pending: Option<Request>,
}

impl Previewer {
    pub fn new() -> Self {
        let (tx, rx) = channel();
        Previewer { tx, rx, busy: false, pending: None }
    }

    pub fn busy(&self) -> bool {
        self.busy
    }

    pub fn request(&mut self, req: Request, ctx: &egui::Context) {
        if self.busy {
            self.pending = Some(req);
        } else {
            self.start(req, ctx);
        }
    }

    /// A finished plan (or why planning failed), if one arrived.
    pub fn poll(&mut self, ctx: &egui::Context) -> Option<Result<Preview, String>> {
        let got = self.rx.try_recv().ok()?;
        self.busy = false;
        if let Some(next) = self.pending.take() {
            self.start(next, ctx);
        }
        Some(got)
    }

    fn start(&mut self, req: Request, ctx: &egui::Context) {
        self.busy = true;
        let (tx, ctx) = (self.tx.clone(), ctx.clone());
        std::thread::spawn(move || {
            let result = build(req).map_err(|e| format!("{e:#}"));
            let _ = tx.send(result);
            ctx.request_repaint();
        });
    }
}

fn build(req: Request) -> anyhow::Result<Preview> {
    let outcome = auto::plan(&req.image, &req.prof, &req.opts)?;
    let auto = outcome.note();
    let (planned, prof, sim) = (outcome.planned, outcome.prof, outcome.sim);
    let (est, _) = estimate::estimate(&planned.plan, &prof.timing);
    Ok(Preview {
        id: req.id,
        painted: to_color_image(&sim.preview),
        target: to_color_image(&sim.target),
        fitted: to_color_image(&planned.src),
        est_secs: est.seconds,
        colors: planned.q.palette.len(),
        error: sim.fidelity.error,
        auto,
        planned: Arc::new(planned),
        prof: Arc::new(prof),
    })
}

pub fn to_color_image(img: &RgbImage) -> ColorImage {
    ColorImage::from_rgb([img.width() as usize, img.height() as usize], img.as_raw())
}
