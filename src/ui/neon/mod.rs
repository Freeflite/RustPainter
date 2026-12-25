// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! The window when the sign set up is a neon sign: its own settings panel, an animated
//! preview of the frames, and its own Paint button. Everything else (top bar, sign
//! panel, job log) is shared with regular signs.

mod bar;
mod panel;
mod settings;
mod view;
mod worker;

use super::jobs::{Jobs, NeonRun};
use crate::game::setup_file::Setup;
use crate::neon::sign::NeonSetup;
use crate::sign::Sign;
use eframe::egui;
use egui::{RichText, TextureOptions, Ui};
use image::RgbaImage;
use rustpainter_core::anim::{self, Preset};
use settings::NeonSettings;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};
use view::{Playback, Textures};
use worker::{NeonPreview, NeonRequest, NeonWorker};

/// Settings must sit still this long before planning starts.
const SETTLE: Duration = Duration::from_millis(350);

/// What a plan was made from: settings, the main picture and the sign.
#[derive(Clone, PartialEq)]
struct Key {
    settings: NeonSettings,
    picture: Option<PathBuf>,
    setup: String,
}

pub struct NeonUi {
    settings: NeonSettings,
    saved: NeonSettings,
    worker: NeonWorker,
    shown: Option<(NeonPreview, Textures)>,
    error: Option<String>,
    requested: Option<Key>,
    request_id: u64,
    changed_at: Instant,
    playback: Playback,
    /// Loaded pictures by path (the main one and the per-frame ones).
    cache: Vec<(PathBuf, Arc<RgbaImage>)>,
    suggested: Vec<Preset>,
}

impl NeonUi {
    pub fn new() -> NeonUi {
        let settings = NeonSettings::load();
        NeonUi {
            saved: settings.clone(),
            settings,
            worker: NeonWorker::new(),
            shown: None,
            error: None,
            requested: None,
            request_id: 0,
            changed_at: Instant::now() - SETTLE,
            playback: Playback::default(),
            cache: Vec::new(),
            suggested: Vec::new(),
        }
    }

    /// Plan again (after setup, calibration or a paint).
    pub fn replan(&mut self) {
        self.requested = None;
    }

    fn load(&mut self, path: &Path) -> Result<Arc<RgbaImage>, String> {
        if let Some((_, img)) = self.cache.iter().find(|(p, _)| p == path) {
            return Ok(img.clone());
        }
        let img = image::open(path).map_err(|e| format!("couldn't open {}: {e}", path.display()))?.to_rgba8();
        let img = Arc::new(img);
        self.cache.push((path.to_path_buf(), img.clone()));
        if self.cache.len() > 12 {
            self.cache.remove(0);
        }
        Ok(img)
    }

    fn pictures(&mut self, main: Option<&Path>) -> Result<Vec<Arc<RgbaImage>>, String> {
        let paths: Vec<PathBuf> = match self.settings.source {
            crate::neon::frames::NeonSource::Pictures => self.settings.pictures.clone(),
            _ => main.map(Path::to_path_buf).into_iter().collect(),
        };
        paths.iter().map(|p| self.load(p)).collect()
    }

    fn plan_if_needed(&mut self, ctx: &egui::Context, setup: &Setup, neon: &NeonSetup, sign: &Sign, main: Option<&Path>) {
        let key = Key { settings: self.settings.clone(), picture: main.map(Path::to_path_buf), setup: format!("{:?}{:?}", setup.canvas, neon) };
        if self.requested.as_ref() == Some(&key) {
            return;
        }
        if self.changed_at.elapsed() < SETTLE {
            ctx.request_repaint_after(SETTLE);
            return;
        }
        self.requested = Some(key);
        let pictures = match self.pictures(main) {
            Ok(p) => p,
            Err(e) => return self.error = Some(e),
        };
        self.suggested = match (self.settings.source, pictures.first()) {
            (crate::neon::frames::NeonSource::Text, _) => anim::suggest(&RgbaImage::new(8, 2), true),
            (_, Some(p)) => anim::suggest(p, false),
            _ => Vec::new(),
        };
        let prof = match crate::pipeline::load_profile(sign.is_calibrated().then_some(sign.profile.as_path())) {
            Ok((p, _)) => p,
            Err(e) => return self.error = Some(format!("{e:#}")),
        };
        self.request_id += 1;
        let grid = neon.grid(setup.canvas);
        let req = NeonRequest { id: self.request_id, settings: self.settings.clone(), pictures, frames: neon.frames(), grid, prof };
        self.worker.request(req, ctx);
    }

    fn take_preview(&mut self, ctx: &egui::Context) {
        match self.worker.poll(ctx) {
            Some(Ok(p)) => {
                let tex = |name: String, img: &egui::ColorImage| ctx.load_texture(name, img.clone(), TextureOptions::LINEAR);
                let lit = p.lit.iter().enumerate().map(|(i, c)| tex(format!("neon_lit{i}"), c)).collect();
                let source = p.source.iter().enumerate().map(|(i, c)| tex(format!("neon_src{i}"), c)).collect();
                self.shown = Some((p, Textures { lit, source }));
                self.error = None;
            }
            Some(Err(e)) => self.error = Some(e),
            None => {}
        }
    }

    /// The right-hand settings panel.
    pub fn settings_panel(&mut self, ui: &mut Ui, neon: &NeonSetup) {
        let before = self.settings.clone();
        panel::show(ui, &mut self.settings, &panel::PanelInput { frames: neon.frames(), suggested: &self.suggested });
        if self.settings != before {
            self.changed_at = Instant::now();
        }
    }

    /// The middle: frame tabs and pictures; plans when the settings settle. `main` is the
    /// picture opened at the top.
    pub fn center(&mut self, ui: &mut Ui, setup: &Setup, neon: &NeonSetup, sign: &Sign, main: Option<&Path>) {
        let ctx = ui.ctx().clone();
        self.take_preview(&ctx);
        self.plan_if_needed(&ctx, setup, neon, sign, main);
        if self.settings != self.saved {
            self.settings.save();
            self.saved = self.settings.clone();
        }
        match &self.shown {
            Some((p, tex)) => view::show(ui, tex, &p.planned.plan, &mut self.playback),
            None if self.error.is_some() => {}
            None => {
                ui.centered_and_justified(|ui| ui.label(RichText::new("Open a picture, or pick Text on the right.").size(18.0).weak()));
            }
        }
    }

    /// The bottom bar; returns a run to start when Paint or Resume is pressed.
    pub fn bar(&mut self, ui: &mut Ui, jobs: &mut Jobs, sign: &Sign) -> Option<NeonRun> {
        let fresh = self.requested.is_some() && !self.worker.busy() && self.shown.as_ref().is_some_and(|(p, _)| p.id == self.request_id);
        let input = bar::BarInput {
            preview: self.shown.as_ref().map(|(p, _)| p),
            planning: self.worker.busy(),
            error: self.error.as_deref(),
            ready: fresh,
        };
        bar::show(ui, jobs, &input, sign)
    }
}
