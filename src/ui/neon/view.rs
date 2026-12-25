// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! The middle of the window for a neon sign: frame tabs, then each frame's picture next
//! to how it will look lit. It loops through the frames like the sign will, until a tab
//! is clicked.

use eframe::egui;
use egui::{pos2, vec2, Color32, Rect, RichText, TextureHandle, Ui};
use rustpainter_core::neon::NeonPlan;
use std::time::{Duration, Instant};

/// Seconds per frame in the looping preview: the sign's faster speed. (The sign's own
/// speed, 0.5 s or 2 s, is set in the world by holding E on it, not in the editor.)
const SPF: f32 = 0.5;

/// Shown frame and playback.
pub struct Playback {
    pub frame: usize,
    pub playing: bool,
    flipped: Instant,
}

impl Default for Playback {
    fn default() -> Self {
        Playback { frame: 0, playing: true, flipped: Instant::now() }
    }
}

/// Textures for one finished plan.
pub struct Textures {
    pub lit: Vec<TextureHandle>,
    pub source: Vec<TextureHandle>,
}

pub fn show(ui: &mut Ui, tex: &Textures, plan: &NeonPlan, pb: &mut Playback) {
    let n = tex.lit.len();
    if n == 0 {
        return;
    }
    if pb.playing && n > 1 && pb.flipped.elapsed().as_secs_f32() >= SPF {
        pb.frame = (pb.frame + 1) % n;
        pb.flipped = Instant::now();
    }
    pb.frame = pb.frame.min(n - 1);
    if n > 1 {
        tabs(ui, plan, pb);
        ui.ctx().request_repaint_after(Duration::from_millis(50));
    }
    ui.columns(2, |cols| {
        cols[0].label(RichText::new("Picture").strong());
        picture(&mut cols[0], &tex.source[pb.frame]);
        cols[1].label(RichText::new("How it will look lit").strong());
        picture(&mut cols[1], &tex.lit[pb.frame]);
    });
}

fn tabs(ui: &mut Ui, plan: &NeonPlan, pb: &mut Playback) {
    ui.horizontal(|ui| {
        for (k, f) in plan.frames.iter().enumerate() {
            let strokes: usize = f.steps.iter().map(|s| s.strokes.len()).sum();
            let how = if k == 0 { "full" } else if f.copy_previous { "copy + fix" } else { "fresh" };
            let label = format!("Frame {}  ·  {how}, {strokes} strokes", k + 1);
            if ui.selectable_label(pb.frame == k && !pb.playing, label).clicked() {
                pb.frame = k;
                pb.playing = false;
            }
        }
        ui.separator();
        let play = if pb.playing { "Pause" } else { "Play" };
        if ui.button(play).clicked() {
            pb.playing = !pb.playing;
            pb.flipped = Instant::now();
        }
    });
    ui.add_space(4.0);
}

/// The texture as large as fits, keeping its shape.
fn picture(ui: &mut Ui, tex: &TextureHandle) {
    let [w, h] = tex.resolution().map(|v| v as f32);
    let (area, _) = ui.allocate_exact_size(ui.available_size(), egui::Sense::hover());
    let k = (area.width() / w).min(area.height() / h);
    let r = Rect::from_center_size(area.center(), vec2(w * k, h * k));
    ui.painter_at(area).image(tex.id(), r, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
}
