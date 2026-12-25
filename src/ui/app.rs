// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! The window: holds the state and lays out the panels.

use eframe::egui;
use super::jobs::{Jobs, Kind, PaintRun};
use super::neon::NeonUi;
use super::paint_bar::{self, Action, BarInput};
use super::preview::{Preview, Previewer, Request};
use super::settings::Settings;
use super::source::Source;
use super::views::{self, CropDrag, Zoom};
use super::about::About;
use super::{settings_panel, sign_panel};
use crate::paint::Position;
use crate::pipeline;
use crate::sign::Sign;
use egui::{RichText, TextureHandle, TextureOptions, Ui};
use std::path::Path;
use std::time::{Duration, Instant};

/// Settings must sit still this long before planning starts.
const SETTLE: Duration = Duration::from_millis(350);

#[derive(Clone, Copy, PartialEq, Eq)]
enum Show {
    Painted,
    Target,
    Fitted,
}

struct Shown {
    preview: Preview,
    painted: TextureHandle,
    target: TextureHandle,
    fitted: TextureHandle,
}

pub struct App {
    settings: Settings,
    saved: Settings,
    sign: Sign,
    source: Option<Source>,
    open_error: Option<String>,
    previewer: Previewer,
    shown: Option<Shown>,
    plan_error: Option<String>,
    /// Settings the newest plan request used, and when they last changed.
    requested: Option<Settings>,
    /// Id of the newest plan request: Paint only paints the plan that answers it.
    request_id: u64,
    changed_at: Instant,
    show: Show,
    zoom: Zoom,
    crop_drag: Option<CropDrag>,
    jobs: Jobs,
    /// The window's neon side, used when the sign set up is a neon sign.
    neon: NeonUi,
    /// The user closed the window during a job: close once it has stopped.
    closing: bool,
    about: About,
}

impl App {
    pub fn new(ctx: &egui::Context) -> App {
        // Readable on a big monitor at 100% Windows scaling.
        if ctx.native_pixels_per_point().unwrap_or(1.0) < 1.2 {
            ctx.set_zoom_factor(1.3);
        }
        let settings = Settings::load();
        let mut app = App {
            saved: settings.clone(),
            settings,
            sign: Sign::current(),
            source: None,
            open_error: None,
            previewer: Previewer::new(),
            shown: None,
            plan_error: None,
            requested: None,
            request_id: 0,
            changed_at: Instant::now() - SETTLE,
            show: Show::Painted,
            zoom: Zoom::default(),
            crop_drag: None,
            jobs: Jobs::new(ctx),
            neon: NeonUi::new(),
            closing: false,
            about: About::new(),
        };
        if let Some(p) = app.settings.image.clone() {
            app.open(&p, ctx, false);
        }
        app
    }

    fn open(&mut self, path: &Path, ctx: &egui::Context, fresh: bool) {
        match Source::open(path, ctx) {
            Ok(s) => {
                self.source = Some(s);
                self.open_error = None;
                self.settings.image = Some(path.to_path_buf());
                if fresh {
                    self.settings.crop = None;
                    self.zoom = Zoom::default();
                }
            }
            Err(e) => self.open_error = Some(format!("{e:#}")),
        }
    }

    /// The canvas shape (width / height) of the sign.
    fn canvas_aspect(&self) -> f32 {
        self.sign.aspect().unwrap_or(1.0)
    }

    /// Starts planning when the settings have settled and differ from the last request.
    fn plan_if_needed(&mut self, ctx: &egui::Context) {
        let Some(src) = &self.source else { return };
        if self.requested.as_ref() == Some(&self.settings.plan_key()) || self.crop_drag.is_some() {
            return;
        }
        if self.changed_at.elapsed() < SETTLE {
            ctx.request_repaint_after(SETTLE);
            return;
        }
        self.requested = Some(self.settings.plan_key());
        let opts = self.settings.plan_opts(src.rgb.width(), src.rgb.height());
        let loaded = match self.sign.is_calibrated() {
            true => pipeline::load_profile(Some(&self.sign.profile)).map(|p| p.0),
            false => pipeline::builtin_profile(),
        };
        let mut prof = match loaded {
            Ok(p) => p,
            Err(e) => return self.plan_error = Some(format!("{e:#}")),
        };
        if let Some(setup) = self.sign.setup() {
            pipeline::fit_to_setup(&mut prof, &setup);
        }
        pipeline::apply_detail(&mut prof, opts.detail);
        self.request_id += 1;
        self.previewer.request(Request { id: self.request_id, image: src.rgb.clone(), prof, opts }, ctx);
    }

    fn take_preview(&mut self, ctx: &egui::Context) {
        match self.previewer.poll(ctx) {
            Some(Ok(p)) => {
                let tex = |name: &str, img: &egui::ColorImage| ctx.load_texture(name, img.clone(), TextureOptions::NEAREST);
                self.shown = Some(Shown {
                    painted: tex("painted", &p.painted),
                    target: tex("target", &p.target),
                    fitted: tex("fitted", &p.fitted),
                    preview: p,
                });
                self.plan_error = None;
            }
            Some(Err(e)) => self.plan_error = Some(e),
            None => {}
        }
    }

    /// Why Paint can't start now, if it can't.
    fn paint_blocked(&self) -> Option<&'static str> {
        if self.source.is_none() {
            Some("Open an image first.")
        } else if !self.sign.is_set_up() {
            Some("Set up the sign first (left panel).")
        } else if !self.sign.is_calibrated() {
            Some("This PC isn't calibrated: set up the sign again (it calibrates the first time).")
        } else if self.plan_error.is_some() {
            Some("Planning failed: change the settings and try again.")
        } else if self.previewer.busy()
            || self.shown.as_ref().map(|s| s.preview.id) != Some(self.request_id)
            || self.requested.as_ref() != Some(&self.settings.plan_key())
        {
            Some("Wait for the plan to finish.")
        } else {
            None
        }
    }

    fn top_bar(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.heading("RustPainter");
            ui.separator();
            if ui.button("Open image…").clicked() {
                if let Some(p) = rfd::FileDialog::new().add_filter("Images", &["png", "jpg", "jpeg"]).pick_file() {
                    self.open(&p, ui.ctx(), true);
                }
            }
            match (&self.source, &self.open_error) {
                (_, Some(e)) => {
                    ui.colored_label(ui.visuals().error_fg_color, e);
                }
                (Some(s), None) => {
                    ui.label(RichText::new(s.name()).strong());
                    ui.label(RichText::new(format!("{}x{}", s.rgb.width(), s.rgb.height())).weak());
                }
                (None, None) => {
                    ui.label(RichText::new("or drop an image on the window").weak());
                }
            }
        });
    }

    fn pictures(&mut self, ui: &mut Ui) {
        let Some(src) = &self.source else {
            ui.centered_and_justified(|ui| ui.label(RichText::new("Open an image to start.").size(18.0).weak()));
            return;
        };
        let aspect = self.canvas_aspect();
        let tex = src.tex.clone();
        ui.columns(2, |cols| {
            cols[0].horizontal(|ui| {
                ui.label(RichText::new("Your image").strong());
                ui.add_space(8.0);
                let stretch = ui.checkbox(&mut self.settings.stretch, "Stretch to fill").on_hover_text(
                    "Off: the crop box keeps the sign's shape, and the whole image fits in with bands of its \
                     border colour. On: draw any box (or use the whole image) and it's stretched to fill the sign, \
                     squashing it if the shapes differ.",
                );
                if stretch.changed() {
                    // A box drawn freely doesn't have the sign's shape: start again from the whole image.
                    if !self.settings.stretch {
                        self.settings.crop = None;
                    }
                    self.changed_at = Instant::now();
                }
            });
            let shape = (!self.settings.stretch).then_some(aspect);
            if views::crop_view(&mut cols[0], &tex, &mut self.settings.crop, shape, &mut self.crop_drag) {
                self.changed_at = Instant::now();
            }
            cols[1].horizontal(|ui| {
                ui.label(RichText::new("How it will paint").strong());
                ui.add_space(8.0);
                ui.selectable_value(&mut self.show, Show::Painted, "Painted").on_hover_text("Simulated result in the game");
                ui.selectable_value(&mut self.show, Show::Target, "Colours").on_hover_text("The reduced colours it aims for");
                ui.selectable_value(&mut self.show, Show::Fitted, "Source").on_hover_text("Your image at the canvas size");
            });
            match &self.shown {
                Some(s) => {
                    let tex = match self.show {
                        Show::Painted => &s.painted,
                        Show::Target => &s.target,
                        Show::Fitted => &s.fitted,
                    };
                    views::zoom_view(&mut cols[1], tex, &mut self.zoom);
                }
                None => {
                    cols[1].centered_and_justified(|ui| ui.spinner());
                }
            }
        });
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        if let Some(done) = self.jobs.poll() {
            if matches!(done, Kind::Setup | Kind::Calibrate | Kind::Paint) {
                // New canvas box, calibration, or texels a paint check learnt: plan again.
                self.requested = None;
                self.neon.replan();
            }
        }
        let setup = self.sign.setup();
        let neon = setup.as_ref().and_then(|s| s.neon.clone().map(|n| (s.clone(), n)));
        self.take_preview(&ctx);
        // Never quit mid-stroke (the mouse button could stay held): stop, then close.
        if ctx.input(|i| i.viewport().close_requested()) && self.jobs.running.is_some() {
            self.jobs.stop();
            self.closing = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
        }
        if self.closing && self.jobs.running.is_none() {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        if let Some(p) = ctx.input(|i| i.raw.dropped_files.iter().map(|f| f.path().to_path_buf()).find(|p| !p.as_os_str().is_empty())) {
            self.open(&p, &ctx, true);
        }

        egui::Panel::top("top").show(ui, |ui| {
            ui.add_space(4.0);
            self.top_bar(ui);
            ui.add_space(2.0);
        });
        if let Some((setup, neon)) = &neon {
            // A neon sign: its own panels, preview and Paint button.
            let run = egui::Panel::bottom("bar").show(ui, |ui| self.neon.bar(ui, &mut self.jobs, &self.sign)).inner;
            egui::Panel::left("sign").resizable(false).exact_size(190.0).show(ui, |ui| {
                ui.add_space(6.0);
                sign_panel::show(ui, &self.sign, &mut self.jobs, &mut self.settings.guard);
                self.about.show(ui, self.jobs.running.is_none());
            });
            egui::Panel::right("settings").resizable(false).exact_size(settings_panel::WIDTH).show(ui, |ui| {
                ui.add_space(6.0);
                self.neon.settings_panel(ui, neon);
            });
            let main = self.source.as_ref().map(|s| s.path.clone());
            egui::CentralPanel::default().show(ui, |ui| self.neon.center(ui, setup, neon, &self.sign, main.as_deref()));
            if let Some(run) = run {
                self.jobs.start_neon_paint(run, &ctx);
            }
            crate::game::guard::configure(self.settings.guard);
            if self.settings != self.saved {
                self.settings.save();
                self.saved = self.settings.clone();
            }
            return;
        }
        let blocked = self.paint_blocked();
        let bar = BarInput {
            preview: self.shown.as_ref().map(|s| &s.preview),
            planning: self.previewer.busy(),
            plan_error: self.plan_error.as_deref(),
            blocked,
        };
        let action = egui::Panel::bottom("bar").show(ui, |ui| paint_bar::show(ui, &mut self.jobs, &bar)).inner;
        egui::Panel::left("sign").resizable(false).exact_size(190.0).show(ui, |ui| {
            ui.add_space(6.0);
            sign_panel::show(ui, &self.sign, &mut self.jobs, &mut self.settings.guard);
            self.about.show(ui, self.jobs.running.is_none());
        });
        egui::Panel::right("settings").resizable(false).exact_size(settings_panel::WIDTH).show(ui, |ui| {
            ui.add_space(6.0);
            let before = self.settings.clone();
            settings_panel::show(ui, &mut self.settings);
            if self.settings != before {
                self.changed_at = Instant::now();
            }
        });
        // A started job leaves the window where it is: clicking into Rust puts it behind,
        // or it can sit on a second monitor.
        egui::CentralPanel::default().show(ui, |ui| self.pictures(ui));

        match action {
            Action::None => {}
            Action::Paint => {
                if let (Some(s), Some(src)) = (&self.shown, &self.source) {
                    let run = PaintRun {
                        planned: s.preview.planned.clone(),
                        prof: s.preview.prof.clone(),
                        plan_id: s.preview.id,
                        left_secs: s.preview.est_secs,
                        sign: self.sign.clone(),
                        image_name: src.name(),
                        from: Position::default(),
                        fraction: 0.0,
                    };
                    self.jobs.start_paint(run, &ctx);
                }
            }
            Action::Resume(run) => self.jobs.start_paint(run, &ctx),
        }

        crate::game::guard::configure(self.settings.guard);
        self.plan_if_needed(&ctx);
        if self.settings != self.saved {
            self.settings.save();
            self.saved = self.settings.clone();
        }
    }
}
