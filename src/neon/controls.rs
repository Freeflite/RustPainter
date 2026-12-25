// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! Operating the neon editor's panel: frame buttons, COPY PREVIOUS FRAME, brush or
//! eraser, the 4 sizes, and the hex colour box. Remembers what it last set so repeated
//! settings cost nothing.

use crate::game::controls::type_into;
use crate::game::driver::Driver;
use crate::game::neon_panel::NeonPanel;
use anyhow::{bail, Result};
use rustpainter_core::neon::NeonTool;
use rustpainter_core::profile::UiCfg;

/// After switching frames, the editor redraws the sign before it takes paint.
const FRAME_SETTLE_MS: f32 = 250.0;

pub struct NeonControls {
    panel: NeonPanel,
    ui: UiCfg,
    tool: Option<NeonTool>,
    size: Option<usize>,
    color: Option<[u8; 3]>,
}

impl NeonControls {
    pub fn new(panel: NeonPanel, ui: UiCfg) -> Self {
        NeonControls { panel, ui, tool: None, size: None, color: None }
    }

    /// Forgets what it set, so everything is set again (after a pause the game may have
    /// missed some of it).
    pub fn forget(&mut self) {
        self.tool = None;
        self.size = None;
        self.color = None;
    }

    /// Shows frame `k` (0-based). A static sign has only frame 0 and nothing to click.
    pub fn frame(&mut self, d: &mut Driver, k: usize) -> Result<()> {
        if self.panel.frames.is_empty() {
            if k > 0 {
                bail!("this sign isn't animated, so it has no frame {}", k + 1);
            }
            return Ok(());
        }
        let Some(&at) = self.panel.frames.get(k) else { bail!("this sign has only {} frames", self.panel.frames.len()) };
        d.click(at, self.ui.click_settle_ms)?;
        d.wait(FRAME_SETTLE_MS)
    }

    /// Copies the previous frame into the one showing.
    pub fn copy_previous(&mut self, d: &mut Driver) -> Result<()> {
        let Some(at) = self.panel.copy_previous else { bail!("this sign has no COPY PREVIOUS FRAME button") };
        d.click(at, self.ui.click_settle_ms)?;
        d.wait(FRAME_SETTLE_MS)
    }

    pub fn tool(&mut self, d: &mut Driver, t: NeonTool) -> Result<()> {
        if self.tool != Some(t) {
            let i = match t {
                NeonTool::Brush => 0,
                NeonTool::Eraser => 1,
            };
            d.click(self.panel.tools[i], self.ui.click_settle_ms)?;
            self.tool = Some(t);
        }
        Ok(())
    }

    /// Size 0 (smallest) to 3.
    pub fn size(&mut self, d: &mut Driver, size: usize) -> Result<()> {
        if self.size != Some(size) {
            d.click(self.panel.sizes[size.min(3)], self.ui.click_settle_ms)?;
            self.size = Some(size);
        }
        Ok(())
    }

    pub fn color(&mut self, d: &mut Driver, c: [u8; 3]) -> Result<()> {
        if self.color != Some(c) {
            let text = format!("{}{:02X}{:02X}{:02X}", self.ui.hex_prefix, c[0], c[1], c[2]);
            type_into(d, self.panel.hex, &text, &self.ui)?;
            self.color = Some(c);
        }
        Ok(())
    }
}
