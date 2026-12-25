// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! Frame composition: screenshot, boxes, markers and banner into the back buffer, then to the window.

use windows_sys::Win32::Foundation::RECT;
use windows_sys::Win32::Graphics::Gdi::{BitBlt, HDC, SRCCOPY};

use super::{Session, CURRENT_T, DONE_T};
use crate::draw::{self, Line};

impl Session {
    /// Composes the frame into the back buffer and copies `area` of it to `hdc`.
    pub fn paint(&self, hdc: HDC, area: &RECT) {
        let (x, y) = (area.left, area.top);
        let (w, h) = (area.right - area.left, area.bottom - area.top);
        let dc = self.back.dc();
        // SAFETY: all DCs are valid for the session's lifetime.
        unsafe { BitBlt(dc, x, y, w, h, self.shot.dc(), x, y, SRCCOPY) };
        self.overlays(dc);
        // SAFETY: as above.
        unsafe { BitBlt(hdc, x, y, w, h, dc, x, y, SRCCOPY) };
    }

    fn overlays(&self, dc: HDC) {
        let badge = (22.0 * self.scale).round() as i32;
        for (i, r) in self.picker.confirmed() {
            let color = draw::step_color(i);
            draw::outline(dc, r, DONE_T, color);
            draw::badge(dc, r, DONE_T, badge, &(i + 1).to_string(), color, self.fonts.badge);
        }
        if let Some(r) = self.picker.current() {
            draw::outline(dc, r, CURRENT_T, draw::YELLOW);
        }
        if self.picker.in_review() {
            for m in self.markers.iter().flatten() {
                draw::crosshair(dc, m.x, m.y);
                let (_, h) = draw::measure(dc, &m.label, self.fonts.label);
                draw::halo_text(dc, m.x + 15, m.y - h / 2, &m.label, self.fonts.label, draw::WHITE);
            }
        }
        self.banner(dc);
    }

    fn banner(&self, dc: HDC) {
        let (title, hint, footer) = if self.picker.in_review() {
            let back = match self.steps.len() {
                0 => String::new(),
                n => format!("Backspace = back to step {n}"),
            };
            ("Check that the markers sit on the controls", "Enter = save · R = redo · Esc = cancel", back)
        } else {
            let i = self.picker.step();
            let (title, hint) = &self.steps[i];
            let n = self.steps.len();
            let footer = format!("Step {} of {n} · Backspace = back · Esc = cancel", i + 1);
            (title.as_str(), hint.as_str(), footer)
        };
        let f = &self.fonts;
        let lines = [
            Line { text: title, font: f.title, color: draw::WHITE },
            Line { text: hint, font: f.hint, color: draw::rgb(235, 235, 235) },
            Line { text: &footer, font: f.footer, color: draw::rgb(170, 170, 170) },
        ];
        draw::banner(dc, self.back.w, &lines, &self.shade, self.scale);
    }
}
