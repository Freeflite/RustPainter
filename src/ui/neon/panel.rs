// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! Right panel for a neon sign: what to paint (a picture, a picture per frame, or text),
//! how it moves on an animated sign, and how it turns into neon.

use super::settings::NeonSettings;
use crate::neon::frames::NeonSource;
use eframe::egui;
use egui::{RichText, Ui};
use rustpainter_core::anim::Preset;
use rustpainter_core::neon::NeonStyle;

/// What the panel needs to know about the sign and the current picture.
pub struct PanelInput<'a> {
    pub frames: usize,
    /// Presets that suit what's shown, best first (empty until there's something).
    pub suggested: &'a [Preset],
}

pub fn show(ui: &mut Ui, s: &mut NeonSettings, inp: &PanelInput) {
    ui.heading("Neon");
    ui.add_space(4.0);
    ui.label(RichText::new("What to paint").strong());
    ui.radio_value(&mut s.source, NeonSource::Picture, "A picture").on_hover_text("The picture opened at the top.");
    if inp.frames > 1 {
        ui.radio_value(&mut s.source, NeonSource::Pictures, "A picture per frame")
            .on_hover_text("Your own animation: one picture for each frame, in order.");
    }
    ui.radio_value(&mut s.source, NeonSource::Text, "Text");
    match s.source {
        NeonSource::Pictures => pictures(ui, s, inp.frames),
        NeonSource::Text => text(ui, s),
        NeonSource::Picture => {}
    }

    if inp.frames > 1 && s.source != NeonSource::Pictures {
        ui.add_space(10.0);
        ui.label(RichText::new(format!("Animation ({} frames)", inp.frames)).strong());
        animation(ui, s, inp);
    }

    ui.add_space(10.0);
    ui.label(RichText::new("Look").strong());
    egui::ComboBox::from_id_salt("neon_style").selected_text(style_name(s.style)).show_ui(ui, |ui| {
        for st in [NeonStyle::Auto, NeonStyle::Filled, NeonStyle::Outline] {
            ui.selectable_value(&mut s.style, st, style_name(st));
        }
    });
    ui.add(egui::Slider::new(&mut s.colors, 1..=8).text("colours"));
    ui.checkbox(&mut s.boost, "Bright neon colours").on_hover_text("Push every colour to full brightness, the way neon tubes look.");
}

fn style_name(s: NeonStyle) -> &'static str {
    match s {
        NeonStyle::Auto => "Auto",
        NeonStyle::Filled => "Filled shapes",
        NeonStyle::Outline => "Outlines (line drawing)",
    }
}

fn pictures(ui: &mut Ui, s: &mut NeonSettings, frames: usize) {
    if ui.button("Open pictures…").on_hover_text(format!("Pick up to {frames}, in frame order.")).clicked() {
        if let Some(mut paths) = rfd::FileDialog::new().add_filter("Images", &["png", "jpg", "jpeg"]).pick_files() {
            paths.sort();
            paths.truncate(frames);
            s.pictures = paths;
        }
    }
    for (i, p) in s.pictures.iter().enumerate() {
        let name = p.file_name().map_or_else(|| p.display().to_string(), |n| n.to_string_lossy().into_owned());
        ui.label(RichText::new(format!("{}. {name}", i + 1)).small());
    }
}

fn text(ui: &mut Ui, s: &mut NeonSettings) {
    ui.add(egui::TextEdit::multiline(&mut s.text.text).desired_rows(2).hint_text("OPEN LATE"));
    egui::ComboBox::from_id_salt("neon_font").selected_text(&s.text.font).show_ui(ui, |ui| {
        for f in rustpainter_winio::text::FONTS {
            ui.selectable_value(&mut s.text.font, f.to_string(), *f);
        }
    });
    ui.horizontal(|ui| {
        ui.checkbox(&mut s.text.bold, "Bold");
        ui.color_edit_button_srgb(&mut s.text.color);
        ui.label("colour");
    });
}

fn animation(ui: &mut Ui, s: &mut NeonSettings, inp: &PanelInput) {
    let text = s.source == NeonSource::Text;
    let label = |p: Preset| {
        let tip = if inp.suggested.contains(&p) { "  ★" } else { "" };
        format!("{}{tip}", p.name())
    };
    egui::ComboBox::from_id_salt("neon_preset").selected_text(label(s.preset)).width(190.0).show_ui(ui, |ui| {
        for p in Preset::ALL.into_iter().filter(|p| text || !p.text_only()) {
            let cost = p.relative_cost(inp.frames);
            ui.selectable_value(&mut s.preset, p, label(p)).on_hover_text(format!("About {cost:.1}x the paint time of one frame"));
        }
    });
    if !inp.suggested.is_empty() {
        ui.label(RichText::new("★ suits this picture").small().weak());
    }
}
