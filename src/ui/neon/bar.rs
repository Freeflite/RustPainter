// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! Bottom panel for a neon sign: the estimate, Paint / Resume / Stop, and the running
//! job's progress and messages (shared with regular signs).

use super::worker::NeonPreview;
use crate::neon::paint::NeonPosition;
use crate::report::fmt_dur;
use crate::sign::Sign;
use crate::ui::jobs::{Jobs, NeonRun};
use eframe::egui;
use egui::{Color32, RichText, Ui};

pub struct BarInput<'a> {
    pub preview: Option<&'a NeonPreview>,
    pub planning: bool,
    pub error: Option<&'a str>,
    /// The shown plan matches the current settings.
    pub ready: bool,
}

pub fn show(ui: &mut Ui, jobs: &mut Jobs, b: &BarInput, sign: &Sign) -> Option<NeonRun> {
    let mut start = None;
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        summary(ui, b);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if jobs.running.is_some() {
                if ui.button(RichText::new("Stop").strong()).on_hover_text("Same as F9 in game: stops after the current action.").clicked() {
                    jobs.stop();
                }
                return;
            }
            let blocked = match (b.preview, b.ready) {
                (None, _) => Some("Nothing planned yet."),
                (_, false) => Some("Wait for the plan to finish."),
                _ => None,
            };
            let paint = egui::Button::new(RichText::new("  Paint  ").strong().color(Color32::WHITE)).fill(Color32::from_rgb(40, 110, 200));
            let resp = ui.add_enabled(blocked.is_none(), paint);
            let resp = match blocked {
                Some(why) => resp.on_disabled_hover_text(why),
                None => resp.on_hover_text("Then switch to Rust, open the neon sign and press F9."),
            };
            if let (true, Some(p)) = (resp.clicked(), b.preview) {
                start = Some(NeonRun {
                    planned: p.planned.clone(),
                    prof: p.prof.clone(),
                    left_secs: p.planned.est_secs,
                    sign: sign.clone(),
                    from: NeonPosition::default(),
                    fraction: 0.0,
                });
            }
            if let Some(r) = &jobs.neon_resume {
                let label = format!("Resume ({:.0}% done, about {} left)", 100.0 * r.fraction, fmt_dur(r.left_secs));
                if ui.button(label).on_hover_text("Carries on the stopped painting, as it was planned.").clicked() {
                    start = Some(r.clone());
                }
                if ui.small_button("Forget").on_hover_text("Throw away the stopped painting's place.").clicked() {
                    jobs.neon_resume = None;
                }
            }
        });
    });
    if jobs.running.is_some() || !jobs.log.is_empty() {
        ui.separator();
        crate::ui::paint_bar::status(ui, jobs);
    }
    ui.add_space(4.0);
    start
}

fn summary(ui: &mut Ui, b: &BarInput) {
    if let Some(e) = b.error {
        ui.colored_label(ui.visuals().error_fg_color, e);
        return;
    }
    if let Some(p) = b.preview {
        let plan = &p.planned.plan;
        ui.label(RichText::new(format!("About {}", fmt_dur(p.planned.est_secs))).strong().size(16.0));
        let frames = plan.frames.len();
        if frames > 1 {
            ui.label(RichText::new(format!("{frames} frames")).weak());
        }
        let colours = plan.frames.iter().flat_map(|f| f.steps.iter()).filter(|s| s.tool == rustpainter_core::neon::NeonTool::Brush).map(|s| s.color);
        let mut seen: Vec<[u8; 3]> = Vec::new();
        colours.for_each(|c| if !seen.contains(&c) { seen.push(c) });
        ui.label(RichText::new(format!("{} colours, {:?} style", seen.len(), plan.style)).weak());
        let missed: usize = plan.frames.iter().map(|f| f.missed).sum();
        if missed > 0 {
            ui.label(RichText::new(format!("{missed} cells too fine for the smallest brush")).weak());
        }
    }
    if b.planning {
        ui.spinner();
        ui.label(RichText::new("Planning…").weak());
    }
}
