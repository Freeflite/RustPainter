// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! The RustPainter window (`rustpainter` with no arguments, or `rustpainter ui`).

mod about;
mod app;
mod jobs;
mod neon;
mod paint_bar;
mod preview;
mod quality;
mod settings;
mod settings_panel;
mod sign_panel;
mod source;
mod views;

use anyhow::{anyhow, Result};
use eframe::egui;
use std::path::{Path, PathBuf};

pub fn run() -> Result<()> {
    rustpainter_winio::init();
    let home = find_home();
    // Started by double-click: the console Windows opened for us is just clutter.
    rustpainter_winio::sys::hide_own_console();
    match home {
        Home::Here => {}
        Home::Project(d) => std::env::set_current_dir(d)?,
        Home::Data(d) => {
            std::env::set_current_dir(&d)?;
            // A downloaded copy: offer to install it (the installed copy then opens instead).
            if crate::install::offer_on_first_run(&d) {
                return Ok(());
            }
        }
    }
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("RustPainter")
            .with_inner_size([1480.0, 960.0])
            .with_min_inner_size([900.0, 600.0]),
        ..Default::default()
    };
    eframe::run_native("RustPainter", options, Box::new(|cc| Ok(Box::new(app::App::new(&cc.egui_ctx)))))
        .map_err(|e| anyhow!("couldn't open the window: {e}"))
}

/// Where the window works: the folder with the setup and profiles.
enum Home {
    /// The current folder has them.
    Here,
    /// The nearest folder above the program that has them (e.g. the project folder above
    /// target\release).
    Project(PathBuf),
    /// The user's own data folder: an installed copy, or a downloaded one.
    Data(PathBuf),
}

fn find_home() -> Home {
    let has_data = |d: &Path| d.join("profiles").is_dir() || d.join(crate::sign::SETUP_DIR).is_dir();
    if std::env::current_dir().ok().is_some_and(|d| has_data(&d)) {
        return Home::Here;
    }
    let exe = std::env::current_exe().ok();
    if let Some(d) = exe.as_deref().and_then(|e| e.ancestors().skip(1).take(4).find(|d| has_data(d))) {
        return Home::Project(d.to_path_buf());
    }
    match crate::install::data_dir() {
        Some(d) if std::fs::create_dir_all(&d).is_ok() => Home::Data(d),
        _ => Home::Here,
    }
}
