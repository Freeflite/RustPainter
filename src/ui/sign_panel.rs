// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! Left panel: the sign you're at (set it up, which also measures it, and the first time
//! calibrates the PC), this PC's calibration, and what happens while a run works.

use super::jobs::{Jobs, Kind};
use crate::game::guard;
use crate::sign::Sign;
use eframe::egui;
use egui::{RichText, Ui};

pub fn show(ui: &mut Ui, sign: &Sign, jobs: &mut Jobs, opts: &mut guard::Options) {
    let warn = ui.visuals().warn_fg_color;
    let idle = jobs.running.is_none();

    ui.heading("Sign");
    ui.add_space(4.0);
    match sign.describe() {
        Some(d) if sign.setup().is_some_and(|s| s.is_measured()) => ui.label(RichText::new(d).small()),
        Some(d) => ui.label(RichText::new(d).small().color(warn)),
        None => ui.label(RichText::new("Not set up yet").small().color(warn)),
    };
    ui.add_space(6.0);
    let setup = ui.add_enabled(idle, egui::Button::new("Set up sign…")).on_hover_text(
        "In Rust, open the sign you'll paint and press the camera button. Setup finds the canvas and the paint \
         controls, then paints two thin lines and three dots to measure the sign (about 15 seconds). The first \
         time on a PC it also calibrates (about 2 more minutes). Your painting covers all the marks. Do it again \
         whenever you move to another sign. At a neon sign it needs no boxes: it finds the sign and its controls \
         itself, then paints 4 white dots and erases them to measure the brushes. Banners run off the screen in \
         the camera view: scroll out over the banner until all of it shows, then set up, and paint from that \
         same view.",
    );
    if setup.clicked() {
        jobs.start_setup(sign, ui.ctx());
    }
    if !sign.setup().is_some_and(|s| s.neon.is_some()) {
        ui.add_space(4.0);
        ui.label(
            RichText::new(
                "Neon sign? Set it up the same way and the window switches to neon: text, animations and a picture \
                 per frame.",
            )
            .small()
            .weak(),
        );
    }

    ui.add_space(14.0);
    ui.heading("This PC");
    ui.add_space(4.0);
    if sign.is_calibrated() {
        ui.label(RichText::new("Calibrated").small().weak());
    } else {
        ui.label(RichText::new("First run: setting up the sign includes a one-time calibration step (about 2 more minutes) so painting works properly on this PC.").small().color(warn));
    }
    ui.add_space(6.0);
    let calibrate = ui.add_enabled(idle && sign.is_set_up(), egui::Button::new("Calibrate…")).on_hover_text(
        "The first setup does this. Run it again after changing resolution or graphics settings: paints test \
         marks on the sign to learn how the game takes input and reads colours (about 2 minutes). Painting covers \
         the marks, or press CANCEL in Rust to throw them away.",
    );
    if calibrate.clicked() {
        jobs.start_calibrate(sign, ui.ctx());
    }

    ui.add_space(14.0);
    ui.heading("While it works");
    ui.add_space(4.0);
    ui.checkbox(&mut opts.lock_input, "Lock mouse & keyboard").on_hover_text(
        "While RustPainter paints, measures or calibrates, the mouse and keyboard (remote desktop's too) do \
         nothing except F9, which stops it. A bump can't spoil a stroke. If it pauses because another window \
         took the focus, they work again until you press F9 to carry on. Ctrl+Alt+Del always works.",
    );
    ui.checkbox(&mut opts.overlay, "Status panel in game").on_hover_text(
        "A small panel at the edge of the screen, clear of the sign and its controls, says what RustPainter is \
         doing, how far along it is and how to stop. Clicks go straight through it.",
    );
    if matches!(jobs.running, Some(Kind::Setup | Kind::Calibrate)) {
        ui.add_space(6.0);
        ui.label(RichText::new("Follow the steps below.").weak());
    }
}
