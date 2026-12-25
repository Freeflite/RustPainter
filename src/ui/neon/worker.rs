// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! Plans neon signs in the background: one plan at a time, and if the settings change
//! meanwhile only the newest request runs next.

use super::settings::NeonSettings;
use crate::neon::frames::{self, FrameInput};
use crate::neon::planning::{self, NeonPlanned};
use crate::neon::sign::Grid;
use crate::ui::preview::to_color_image;
use eframe::egui::{self, ColorImage};
use image::{imageops, RgbImage, RgbaImage};
use rustpainter_core::neon;
use rustpainter_core::profile::Profile;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;

/// Preview pixels per grid cell across.
const PREVIEW_SCALE: u32 = 3;

pub struct NeonRequest {
    pub id: u64,
    pub settings: NeonSettings,
    pub pictures: Vec<Arc<RgbaImage>>,
    pub frames: usize,
    pub grid: Grid,
    pub prof: Profile,
}

/// A finished neon plan and what the window shows of it.
pub struct NeonPreview {
    pub id: u64,
    pub planned: Arc<NeonPlanned>,
    pub prof: Arc<Profile>,
    /// How each frame will look lit.
    pub lit: Vec<ColorImage>,
    /// Each frame's picture as planned (on the editor's dark background).
    pub source: Vec<ColorImage>,
}

pub struct NeonWorker {
    tx: Sender<Result<NeonPreview, String>>,
    rx: Receiver<Result<NeonPreview, String>>,
    busy: bool,
    pending: Option<NeonRequest>,
}

impl NeonWorker {
    pub fn new() -> Self {
        let (tx, rx) = channel();
        NeonWorker { tx, rx, busy: false, pending: None }
    }

    pub fn busy(&self) -> bool {
        self.busy
    }

    pub fn request(&mut self, req: NeonRequest, ctx: &egui::Context) {
        if self.busy {
            self.pending = Some(req);
        } else {
            self.start(req, ctx);
        }
    }

    pub fn poll(&mut self, ctx: &egui::Context) -> Option<Result<NeonPreview, String>> {
        let got = self.rx.try_recv().ok()?;
        self.busy = false;
        if let Some(next) = self.pending.take() {
            self.start(next, ctx);
        }
        Some(got)
    }

    fn start(&mut self, req: NeonRequest, ctx: &egui::Context) {
        self.busy = true;
        let (tx, ctx) = (self.tx.clone(), ctx.clone());
        std::thread::spawn(move || {
            let _ = tx.send(build(req).map_err(|e| format!("{e:#}")));
            ctx.request_repaint();
        });
    }
}

fn build(req: NeonRequest) -> anyhow::Result<NeonPreview> {
    let s = &req.settings;
    let input = FrameInput {
        source: s.source,
        pictures: &req.pictures,
        text: &s.text,
        preset: s.preset,
        frames: req.frames,
        aspect: req.grid.aspect(),
    };
    let pictures = frames::build(&input)?;
    let text = s.source == crate::neon::frames::NeonSource::Text;
    let planned = planning::plan(&pictures, &req.grid, &s.cfg(), &req.prof, text);
    let stretch = req.grid.stretch;
    let lit = (0..planned.plan.frames.len()).map(|k| to_color_image(&neon::preview(&planned.plan, k, stretch, PREVIEW_SCALE))).collect();
    let (w, h) = (planned.grid.w as u32 * PREVIEW_SCALE, (planned.grid.h as f32 * PREVIEW_SCALE as f32 * stretch).round() as u32);
    let source = planned.fitted.iter().map(|f| to_color_image(&on_dark(f, w, h))).collect();
    Ok(NeonPreview { id: req.id, planned: Arc::new(planned), prof: Arc::new(req.prof), lit, source })
}

/// A frame picture scaled to `w` x `h` over the editor's dark background.
fn on_dark(img: &RgbaImage, w: u32, h: u32) -> RgbImage {
    let big = imageops::resize(img, w.max(1), h.max(1), imageops::FilterType::Triangle);
    RgbImage::from_fn(big.width(), big.height(), |x, y| {
        let p = big.get_pixel(x, y).0;
        let a = p[3] as f32 / 255.0;
        let bg = [40.0, 44.0, 44.0];
        image::Rgb([0, 1, 2].map(|i| (p[i] as f32 * a + bg[i] * (1.0 - a)).round() as u8))
    })
}
