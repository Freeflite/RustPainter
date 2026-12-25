// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! Bottom panel: the estimate, Paint / Resume / Stop, progress, and what the running job
//! is asking the user to do.

use eframe::egui;
use super::jobs::{Jobs, Kind, PaintRun};
use super::preview::Preview;
use crate::report::fmt_dur;
use egui::{Color32, ProgressBar, RichText, Ui};

/// What the user asked for this frame.
pub enum Action {
    None,
    Paint,
    Resume(PaintRun),
}

pub struct BarInput<'a> {
    pub preview: Option<&'a Preview>,
    pub planning: bool,
    pub plan_error: Option<&'a str>,
    /// Why painting can't start right now (no image, sign not set up, ...).
    pub blocked: Option<&'a str>,
}

pub fn show(ui: &mut Ui, jobs: &mut Jobs, b: &BarInput) -> Action {
    let mut action = Action::None;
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
            let paint = egui::Button::new(RichText::new("  Paint  ").strong().color(Color32::WHITE)).fill(Color32::from_rgb(40, 110, 200));
            let resp = ui.add_enabled(b.blocked.is_none(), paint);
            let resp = match b.blocked {
                Some(why) => resp.on_disabled_hover_text(why),
                None => resp.on_hover_text("Then switch to Rust and press F9."),
            };
            if resp.clicked() {
                action = Action::Paint;
            }
            if let Some(r) = &jobs.resume {
                let label = format!("Resume {} ({:.0}% done, about {} left)", r.image_name, 100.0 * r.fraction, fmt_dur(r.left_secs));
                if ui.button(label).on_hover_text("Carries on the stopped painting, with the settings it started with.").clicked() {
                    action = Action::Resume(r.clone());
                }
                if ui.small_button("Forget").on_hover_text("Throw away the stopped painting's place.").clicked() {
                    jobs.resume = None;
                }
            }
        });
    });
    if let Some(r) = jobs.resume.as_ref().filter(|r| jobs.running.is_none() && b.preview.map(|p| p.id) != Some(r.plan_id)) {
        ui.colored_label(ui.visuals().warn_fg_color, stale_resume(r, b.preview));
    }
    if jobs.running.is_some() || !jobs.log.is_empty() {
        ui.separator();
        status(ui, jobs);
    }
    ui.add_space(4.0);
    action
}

fn summary(ui: &mut Ui, b: &BarInput) {
    if let Some(e) = b.plan_error {
        ui.colored_label(ui.visuals().error_fg_color, e);
        return;
    }
    match b.preview {
        Some(p) => {
            ui.label(RichText::new(format!("About {}", fmt_dur(p.est_secs))).strong().size(16.0));
            ui.label(RichText::new(format!("{} colours", p.colors)).weak());
            ui.label(RichText::new(closeness(p.error)).weak())
                .on_hover_text(format!("How different it looks from your image from a step back: {:.4} (Oklab, lower is closer)", p.error));
            if let Some(note) = &p.auto {
                // "Auto picked Blend", with what the other styles would have taken on hover.
                ui.label(RichText::new(note.split(" (").next().unwrap_or(note)).weak()).on_hover_text(note);
            }
        }
        None if !b.planning => {
            ui.label(RichText::new("Open an image to start.").weak());
        }
        None => {}
    }
    if b.planning {
        ui.spinner();
        ui.label(RichText::new("Planning…").weak());
    }
}

/// Resume would paint the stopped plan, not the one the window shows now.
fn stale_resume(r: &PaintRun, shown: Option<&Preview>) -> String {
    let now = shown.map_or(String::new(), |p| format!(" The {} above is for the current settings.", fmt_dur(p.est_secs)));
    format!(
        "Resume carries on the painting you stopped, with the settings and set-up it started with: about {} left.{now} \
         To paint with the current settings instead, press Forget, then Paint.",
        fmt_dur(r.left_secs)
    )
}

fn closeness(error: f32) -> &'static str {
    match error {
        e if e < 0.02 => "very close to your image",
        e if e < 0.035 => "close to your image",
        e if e < 0.06 => "rough match",
        _ => "loose match",
    }
}

pub fn status(ui: &mut Ui, jobs: &Jobs) {
    if let Some(msg) = &jobs.paused {
        ui.colored_label(ui.visuals().warn_fg_color, RichText::new(msg).strong());
    }
    if jobs.running == Some(Kind::Paint) {
        if let Some(p) = jobs.progress {
            let text = format!(
                "{:.1}%   step {}/{}   stroke {}/{}   {} elapsed   about {} left",
                100.0 * p.fraction,
                (p.step + 1).min(p.steps),
                p.steps,
                p.strokes_done,
                p.strokes_total,
                fmt_dur(p.elapsed),
                fmt_dur(p.left)
            );
            ui.add(ProgressBar::new(p.fraction as f32).text(text));
        }
    }
    // The newest few lines say what to do next; the rest is in the details.
    let tail = jobs.log.len().saturating_sub(4);
    for line in &jobs.log[tail..] {
        ui.label(line);
    }
    if tail > 0 {
        egui::CollapsingHeader::new("Details").id_salt("job_log").show(ui, |ui| {
            egui::ScrollArea::vertical().max_height(160.0).stick_to_bottom(true).show(ui, |ui| {
                for line in &jobs.log {
                    ui.label(RichText::new(line).monospace().size(12.0));
                }
            });
        });
    }
}
