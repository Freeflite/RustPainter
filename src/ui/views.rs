// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! The two picture views: the source image with its crop box, and the zoomable preview.

use eframe::egui;
use egui::{pos2, vec2, Color32, Rect, Sense, Stroke, StrokeKind, TextureHandle, Ui, Vec2};

/// The largest rect of `aspect` (w/h) that fits in `area`, centred.
fn fit(area: Rect, aspect: f32) -> Rect {
    let size = if area.width() / area.height() > aspect {
        vec2(area.height() * aspect, area.height())
    } else {
        vec2(area.width(), area.width() / aspect)
    };
    Rect::from_center_size(area.center(), size)
}

fn aspect_of(tex: &TextureHandle) -> f32 {
    let [w, h] = tex.resolution();
    w as f32 / h.max(1) as f32
}

/// An in-progress drag on the crop view.
#[derive(Clone, Copy)]
pub enum CropDrag {
    /// Drawing a new box from this corner (image fractions).
    Draw(Vec2),
    /// Moving the box; offset from its corner to where it was grabbed.
    Move(Vec2),
}

/// Shows the image with its crop box. Drag to draw a box locked to `aspect` (the canvas
/// shape, width/height; None draws any shape), drag inside it to move it, double-click
/// to use the whole image. Returns true when the crop changed (on release, so planning
/// runs once per drag).
pub fn crop_view(ui: &mut Ui, tex: &TextureHandle, crop: &mut Option<[f32; 4]>, aspect: Option<f32>, drag: &mut Option<CropDrag>) -> bool {
    let (area, resp) = ui.allocate_exact_size(ui.available_size(), Sense::click_and_drag());
    let [iw, ih] = tex.resolution().map(|n| n as f32);
    let r = fit(area, iw / ih);
    let painter = ui.painter_at(area);
    painter.image(tex.id(), r, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
    let to_frac = |p: egui::Pos2| vec2(((p.x - r.min.x) / r.width()).clamp(0.0, 1.0), ((p.y - r.min.y) / r.height()).clamp(0.0, 1.0));
    let mut changed = false;

    if resp.double_clicked() {
        changed = crop.is_some();
        *crop = None;
        *drag = None;
    } else if resp.drag_started() {
        if let Some(p) = resp.interact_pointer_pos().map(to_frac) {
            *drag = Some(match *crop {
                Some([x, y, w, h]) if p.x >= x && p.x <= x + w && p.y >= y && p.y <= y + h => CropDrag::Move(p - vec2(x, y)),
                _ => CropDrag::Draw(p),
            });
        }
    } else if resp.dragged() {
        if let (Some(d), Some(p)) = (*drag, resp.interact_pointer_pos().map(to_frac)) {
            *crop = Some(match (d, *crop) {
                (CropDrag::Move(grab), Some([_, _, w, h])) => {
                    let c = p - grab;
                    [c.x.clamp(0.0, 1.0 - w), c.y.clamp(0.0, 1.0 - h), w, h]
                }
                (_, _) => {
                    let CropDrag::Draw(a) = d else { return false };
                    match aspect {
                        Some(aspect) => locked_box(a, p, aspect, iw, ih),
                        None => [a.x.min(p.x), a.y.min(p.y), (p.x - a.x).abs(), (p.y - a.y).abs()],
                    }
                }
            });
        }
    } else if resp.drag_stopped() && drag.take().is_some() {
        // A click-sized box is a slip, not a crop.
        if crop.is_some_and(|[_, _, w, h]| w < 0.02 || h < 0.02) {
            *crop = None;
        }
        changed = true;
    }

    if let Some([x, y, w, h]) = *crop {
        let c = Rect::from_min_size(r.min + vec2(x * r.width(), y * r.height()), vec2(w * r.width(), h * r.height()));
        let shade = Color32::from_black_alpha(150);
        painter.rect_filled(Rect::from_min_max(r.min, pos2(r.max.x, c.min.y)), 0.0, shade);
        painter.rect_filled(Rect::from_min_max(pos2(r.min.x, c.max.y), r.max), 0.0, shade);
        painter.rect_filled(Rect::from_min_max(pos2(r.min.x, c.min.y), pos2(c.min.x, c.max.y)), 0.0, shade);
        painter.rect_filled(Rect::from_min_max(pos2(c.max.x, c.min.y), pos2(r.max.x, c.max.y)), 0.0, shade);
        painter.rect_stroke(c, 0.0, Stroke::new(1.5, Color32::from_rgb(255, 210, 80)), StrokeKind::Outside);
    }
    resp.on_hover_text(if aspect.is_some() {
        "Drag to crop (locked to the sign's shape), drag inside to move, double-click for the whole image"
    } else {
        "Drag to crop (any shape: it's stretched to fill the sign), drag inside to move, double-click for the whole image"
    });
    changed
}

/// A box from corner `a` toward `p` (image fractions) whose pixel shape is `aspect`,
/// kept inside the image.
fn locked_box(a: Vec2, p: Vec2, aspect: f32, iw: f32, ih: f32) -> [f32; 4] {
    let (dx, dy) = ((p.x - a.x) * iw, (p.y - a.y) * ih);
    // Width in pixels: follow whichever direction the pointer went further.
    let mut wpx = dx.abs().max(dy.abs() * aspect);
    // Room left toward the drag direction.
    let room_x = if dx < 0.0 { a.x * iw } else { (1.0 - a.x) * iw };
    let room_y = if dy < 0.0 { a.y * ih } else { (1.0 - a.y) * ih };
    wpx = wpx.min(room_x).min(room_y * aspect);
    let hpx = wpx / aspect;
    let (w, h) = (wpx / iw, hpx / ih);
    let x = if dx < 0.0 { a.x - w } else { a.x };
    let y = if dy < 0.0 { a.y - h } else { a.y };
    [x, y, w, h]
}

/// Zoom and pan of the preview view: the visible part's centre (0..1) and the zoom
/// factor (1 = the whole picture).
#[derive(Clone, Copy)]
pub struct Zoom {
    pub center: Vec2,
    pub zoom: f32,
}

impl Default for Zoom {
    fn default() -> Self {
        Zoom { center: vec2(0.5, 0.5), zoom: 1.0 }
    }
}

/// Shows `tex` with crisp pixels: scroll to zoom at the cursor, drag to pan,
/// double-click to see it all.
pub fn zoom_view(ui: &mut Ui, tex: &TextureHandle, z: &mut Zoom) {
    let (area, resp) = ui.allocate_exact_size(ui.available_size(), Sense::click_and_drag());
    let r = fit(area, aspect_of(tex));
    if resp.double_clicked() {
        *z = Zoom::default();
    }
    if resp.dragged() {
        z.center -= resp.drag_delta() / r.size() / z.zoom;
    }
    if let Some(hover) = resp.hover_pos() {
        let scroll = ui.input(|i| i.smooth_scroll_delta().y);
        if scroll != 0.0 {
            // Keep the picture point under the cursor still while zooming.
            let rel = (hover - r.center()) / r.size();
            let before = z.center + rel / z.zoom;
            z.zoom = (z.zoom * (scroll / 200.0).exp()).clamp(1.0, 32.0);
            z.center = before - rel / z.zoom;
        }
    }
    let half = 0.5 / z.zoom;
    z.center = vec2(z.center.x.clamp(half, 1.0 - half), z.center.y.clamp(half, 1.0 - half));
    let uv = Rect::from_center_size(z.center.to_pos2(), Vec2::splat(2.0 * half));
    ui.painter_at(area).image(tex.id(), r, uv, Color32::WHITE);
    if z.zoom > 1.01 {
        ui.painter_at(area).text(r.left_bottom() + vec2(6.0, -6.0), egui::Align2::LEFT_BOTTOM, format!("{:.1}x", z.zoom), egui::FontId::proportional(13.0), Color32::from_gray(230));
    }
    resp.on_hover_text("Scroll to zoom, drag to pan, double-click to see it all");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn locked_box_keeps_the_canvas_shape_and_stays_inside() {
        // A square canvas on a 2:1 image: the box is half as wide (as a fraction) as tall.
        let [x, y, w, h] = locked_box(vec2(0.1, 0.1), vec2(0.9, 0.9), 1.0, 200.0, 100.0);
        assert!((w * 200.0 - h * 100.0).abs() < 1e-3);
        assert!(x >= 0.0 && y >= 0.0 && x + w <= 1.0 + 1e-6 && y + h <= 1.0 + 1e-6);
        // Dragging up-left from near the corner stays inside too.
        let [x, y, w, h] = locked_box(vec2(0.2, 0.3), vec2(0.0, 0.0), 1.0, 100.0, 100.0);
        assert!(x >= -1e-6 && y >= -1e-6 && (w - h).abs() < 1e-6);
    }
}
