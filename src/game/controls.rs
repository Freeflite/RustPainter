// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! Sign-editor actions: pick tools and brushes, type into the size/spacing/opacity/hex
//! fields. Remembers what it last set so repeated settings cost nothing.

use super::driver::Driver;
use super::layout::{BrushType, Field, Layout, Tool};
use anyhow::Result;
use rustpainter_core::profile::UiCfg;
use rustpainter_winio::{capture, keys};

pub struct Controls {
    layout: Layout,
    ui: UiCfg,
    fields: [Option<String>; 4],
    brush: Option<BrushType>,
}

impl Controls {
    pub fn new(layout: Layout, ui: UiCfg) -> Self {
        Self { layout, ui, fields: Default::default(), brush: None }
    }

    /// Forgets what it last set, so everything is typed again (after a pause, the game
    /// may have missed or lost some of it).
    pub fn forget(&mut self) {
        self.fields = Default::default();
        self.brush = None;
    }

    pub fn set_hex_prefix(&mut self, prefix: &str) {
        self.ui.hex_prefix = prefix.to_string();
        self.fields[Field::Hex as usize] = None;
    }

    pub fn select_tool(&mut self, d: &mut Driver, t: Tool) -> Result<()> {
        d.click(self.layout.tool(t), self.ui.click_settle_ms)
    }

    pub fn select_brush(&mut self, d: &mut Driver, b: BrushType) -> Result<()> {
        if self.brush != Some(b) {
            d.click(self.layout.brush(b), self.ui.click_settle_ms)?;
            self.brush = Some(b);
        }
        Ok(())
    }

    /// Clicks a field, clears it, types `text` and presses Enter (skipped if unchanged).
    pub fn set_field(&mut self, d: &mut Driver, f: Field, text: &str) -> Result<()> {
        if self.fields[f as usize].as_deref() == Some(text) {
            return Ok(());
        }
        type_into(d, self.layout.field(f), text, &self.ui)?;
        self.fields[f as usize] = Some(text.to_string());
        Ok(())
    }

    pub fn set_size(&mut self, d: &mut Driver, size: f32) -> Result<()> {
        self.set_field(d, Field::Size, &format!("{size:.2}"))
    }

    pub fn set_spacing(&mut self, d: &mut Driver, spacing: f32) -> Result<()> {
        self.set_field(d, Field::Spacing, &format!("{spacing:.2}"))
    }

    pub fn set_opacity(&mut self, d: &mut Driver, opacity: f32) -> Result<()> {
        self.set_field(d, Field::Opacity, &format!("{opacity:.2}"))
    }

    pub fn set_color(&mut self, d: &mut Driver, c: [u8; 3]) -> Result<()> {
        let text = format!("{}{:02X}{:02X}{:02X}", self.ui.hex_prefix, c[0], c[1], c[2]);
        self.set_field(d, Field::Hex, &text)
    }

    /// Sets the colour and reads the preview swatch for the log. The typed hex is
    /// trusted: the swatch isn't a faithful copy of the colour (it's brighter, and bright
    /// colours max out), so it never stops painting.
    pub fn set_color_logged(&mut self, d: &mut Driver, c: [u8; 3]) -> Result<[u8; 3]> {
        self.set_color(d, c)?;
        self.preview_color()
    }

    /// Whether the preview swatch showing `got` means colour `want` is set.
    pub fn preview_matches(&self, got: [u8; 3], want: [u8; 3]) -> bool {
        super::preview_check::matches(got, want, self.ui.preview_gamma)
    }

    /// Average color of the current-colour preview swatch on screen.
    pub fn preview_color(&self) -> Result<[u8; 3]> {
        let r = self.layout.preview();
        let img = capture::capture_rect(r.x, r.y, r.w as u32, r.h as u32)?;
        Ok(crate::calib::measure::average(&img))
    }
}

/// Clicks the text box at `at`, clears it, types `text` and presses Enter.
pub fn type_into(d: &mut Driver, at: (i32, i32), text: &str, ui: &UiCfg) -> Result<()> {
    let kd = ui.key_delay_ms;
    d.click(at, ui.click_settle_ms)?;
    d.tap(keys::END, kd)?;
    for _ in 0..12 {
        d.tap(keys::BACKSPACE, kd)?;
    }
    // Rust's hex box jumps the cursor back to the start after the first character
    // ("1E90E4" came out as "E90E41"), so put it at the end before every character.
    for c in text.chars() {
        d.tap(keys::END, kd)?;
        d.type_text(&c.to_string(), kd)?;
    }
    d.tap(keys::ENTER, kd)?;
    d.wait(ui.field_settle_ms)
}
