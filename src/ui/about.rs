// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! The foot of the left panel: version, license, and installing this copy.

use crate::install::{self, Status};
use eframe::egui;
use egui::{RichText, Ui};

pub struct About {
    /// Read at start and after installing (it reads the registry).
    status: Status,
    /// What the last Install did: (worked, message).
    outcome: Option<(bool, String)>,
}

impl About {
    pub fn new() -> About {
        About { status: install::status(), outcome: None }
    }

    pub fn show(&mut self, ui: &mut Ui, idle: bool) {
        ui.add_space(14.0);
        ui.heading("About");
        ui.add_space(4.0);
        ui.label(RichText::new(format!("RustPainter {} · © 2026 FreeFlite", env!("CARGO_PKG_VERSION"))).small());
        ui.label(
            RichText::new("Free for noncommercial use (PolyForm Noncommercial 1.0.0). Selling it, or anything built on it, needs permission.")
                .small()
                .weak(),
        );
        ui.hyperlink_to(RichText::new("github.com/Freeflite/RustPainter").small(), install::URL);
        ui.add_space(6.0);
        let data = install::data_dir().map_or_else(String::new, |d| d.display().to_string());
        let hover = format!(
            "Copies RustPainter into your own programs folder (no administrator needed) and adds it to the Start menu \
             and to Settings → Apps, where it can be uninstalled. Sign setups, calibration and settings live in {data}; \
             the ones this copy uses come along."
        );
        match &self.status {
            Status::ThisCopy => {
                ui.label(RichText::new("Installed: in the Start menu and Settings → Apps.").small().weak());
            }
            Status::Other(v) => {
                let v = v.as_deref().unwrap_or("another version");
                ui.label(RichText::new(format!("Version {v} is installed; this copy isn't it.")).small().weak());
                if ui.add_enabled(idle, egui::Button::new("Install this version")).on_hover_text(hover).clicked() {
                    self.install();
                }
            }
            Status::NotInstalled => {
                if ui.add_enabled(idle, egui::Button::new("Install")).on_hover_text(hover).clicked() {
                    self.install();
                }
            }
        }
        if let Some((ok, msg)) = &self.outcome {
            let colour = if *ok { ui.visuals().weak_text_color() } else { ui.visuals().warn_fg_color };
            ui.label(RichText::new(msg).small().color(colour));
        }
    }

    fn install(&mut self) {
        let here = std::env::current_dir().ok();
        self.outcome = Some(match install::install(here.as_deref()) {
            Ok(msg) => (true, msg),
            Err(e) => (false, format!("Couldn't install: {e:#}")),
        });
        self.status = install::status();
    }
}
