// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! Right panel: how the image gets painted. Simple mode has one Faster / Better slider;
//! advanced mode has every setting on its own.

use super::quality;
use super::settings::{Settings, Style};
use eframe::egui;
use egui::{RichText, Slider, Ui};
use rustpainter_core::tone::Tone;

/// The panel's width, in points: room for the widest row of buttons (Tone).
pub const WIDTH: f32 = 250.0;

pub fn show(ui: &mut Ui, s: &mut Settings) {
    ui.heading("Painting");
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        let was = s.simple;
        ui.selectable_value(&mut s.simple, true, "Simple").on_hover_text("One slider from faster to better-looking.");
        ui.selectable_value(&mut s.simple, false, "Advanced").on_hover_text("Every setting on its own slider.");
        if was && !s.simple {
            // Start from the same plan the simple slider made.
            s.spell_out();
        }
    });
    ui.add_space(6.0);

    ui.label("Style");
    ui.horizontal_wrapped(|ui| {
        ui.selectable_value(&mut s.style, Style::Auto, "Auto").on_hover_text(
            "Plans the image as Flat, Blend and (for bright lines on a dark background) Glow, and keeps the one that looks \
             best for its paint time. The Quality slider decides how much time counts.",
        );
        ui.selectable_value(&mut s.style, Style::Flat, "Flat").on_hover_text("Solid colours. Crispest; best for pixel art and logos.");
        ui.selectable_value(&mut s.style, Style::Blend, "Blend").on_hover_text(
            "Flat colours for the shapes, skipping specks you wouldn't see from a step back, plus see-through glazes \
             (hard and medium brush) for shading and splatter flecks for texture. Much faster on detailed images and photos.",
        );
        ui.selectable_value(&mut s.style, Style::Glow, "Glow").on_hover_text("Neon: dim halo colours become soft glows (medium brush) around bright lines.");
    });
    ui.add_space(6.0);

    ui.label("Tone");
    ui.horizontal_wrapped(|ui| {
        ui.selectable_value(&mut s.tone, Tone::Color, "Colour").on_hover_text("The image's own colours.");
        ui.selectable_value(&mut s.tone, Tone::Grey, "Grey").on_hover_text("Shades of grey, keeping every pixel's lightness.");
        ui.selectable_value(&mut s.tone, Tone::Green, "Green").on_hover_text("Shades of green, like an old green-screen terminal.");
        ui.selectable_value(&mut s.tone, Tone::Amber, "Amber").on_hover_text("Shades of amber, like an old amber terminal.");
    });
    ui.add_space(8.0);

    if s.simple {
        simple(ui, s);
    } else {
        advanced(ui, s);
    }

    let was = s.pixel_art;
    ui.checkbox(&mut s.pixel_art, "Pixel art").on_hover_text("Scale with hard pixel edges, and use the square brush.");
    if s.pixel_art && !was {
        s.square_brush = true;
    }
    ui.add_space(8.0);

    ui.label("Crop");
    match s.crop {
        None => {
            ui.label(RichText::new("Whole image. Drag on your image to crop.").weak());
        }
        Some([x, y, w, h]) => {
            ui.label(RichText::new(format!("{:.0}% x {:.0}% from ({:.0}%, {:.0}%)", w * 100.0, h * 100.0, x * 100.0, y * 100.0)).weak());
            if ui.small_button("Use the whole image").clicked() {
                s.crop = None;
            }
        }
    }
}

fn simple(ui: &mut Ui, s: &mut Settings) {
    ui.label("Quality").on_hover_text("Left paints faster, right looks more like your image. The time estimate updates as you slide.");
    ui.horizontal(|ui| {
        ui.label(RichText::new("Faster").weak());
        ui.add(Slider::new(&mut s.quality, 0.0..=1.0).show_value(false));
        ui.label(RichText::new("Better").weak());
    });
    let d = quality::derive(s.quality);
    ui.label(RichText::new(quality::describe(&d, matches!(s.style, Style::Blend | Style::Auto))).weak().small());
    ui.add_space(8.0);
}

fn advanced(ui: &mut Ui, s: &mut Settings) {
    if matches!(s.style, Style::Blend | Style::Auto) {
        ui.label("Trim fine detail").on_hover_text(
            "Leaves out small strokes that barely change how the painting looks from a step back, and lets glazes \
             get those areas' colour right instead. 0 = paint every speck. Higher = faster, softer fine detail.",
        );
        ui.add(Slider::new(&mut s.trim, 0.0..=10.0).step_by(0.5));
        ui.add_space(4.0);
        ui.label("Texture").on_hover_text(
            "Splatter and rough-brush flecks where your image is busier than the painting (foliage, gravel, fur), in the \
             colours that went missing. 0 = none. Higher = more flecks.",
        );
        ui.add(Slider::new(&mut s.texture, 0.0..=3.0).step_by(0.25));
        ui.add_space(4.0);
    }

    ui.label("Colours");
    ui.add(Slider::new(&mut s.colors, 2..=128).logarithmic(true));
    ui.add_space(4.0);

    ui.label("Detail").on_hover_text("1 = the finest the brush can place. 0.5 = half as fine and much faster.");
    ui.add(Slider::new(&mut s.detail, 0.25..=1.0).step_by(0.05).fixed_decimals(2));
    ui.add_space(4.0);

    ui.label("Smooth away dithering").on_hover_text(
        "Blurs the image first (in its own pixels), melting checkerboard dithering into the shades it imitates. 0 = off.",
    );
    ui.add(Slider::new(&mut s.smooth, 0.0..=12.0).step_by(0.5));
    ui.add_space(4.0);

    ui.label("Merge specks smaller than").on_hover_text("Tiny islands of colour get merged into their surroundings (in grid cells).");
    ui.add(Slider::new(&mut s.min_area, 1..=30).suffix(" cells"));
    ui.add_space(8.0);

    ui.label("Brush tip");
    ui.horizontal(|ui| {
        ui.selectable_value(&mut s.square_brush, false, "Round");
        ui.selectable_value(&mut s.square_brush, true, "Square").on_hover_text("Crisp squares and rectangles.");
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Widest the panel's content gets, and the width it has, in points.
    fn measure(s: &mut Settings) -> (f32, f32) {
        let ctx = egui::Context::default();
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1600.0, 1000.0));
        let mut got = (0.0, 0.0);
        for _ in 0..2 {
            let input = egui::RawInput { screen_rect: Some(screen), ..Default::default() };
            let mut out = ctx.run_ui(input, |ui| {
                egui::Panel::right("settings").resizable(false).exact_size(WIDTH).show(ui, |ui| {
                    let room = ui.available_width();
                    show(ui, s);
                    got = (ui.min_rect().width(), room);
                });
            });
            // No renderer here to upload the font texture; egui asserts it was handled.
            out.textures_delta.clear();
        }
        got
    }

    #[test]
    fn everything_fits_the_column() {
        for simple in [true, false] {
            let mut s = Settings { simple, crop: Some([0.14, 0.1, 0.7, 0.32]), ..Settings::default() };
            let (used, room) = measure(&mut s);
            assert!(used <= room + 0.5, "simple {simple}: content {used} wide in a {room} column");
        }
    }
}
