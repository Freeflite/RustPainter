// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! What setup knows about a neon sign: its panel, how big each brush size paints on
//! screen, and how stretched its texture pixels are. From that comes the planning grid:
//! cells in which the game's brush is round, and where each cell is on screen.

use crate::game::neon_panel::NeonPanel;
use crate::game::rect::ScreenRect;
use rustpainter_core::neon::NeonBrushes;
use serde::{Deserialize, Serialize};

/// Bright-core width of each brush size's dab on the square sign at 2560 x 1440, where
/// the mesh was 884 px across (measured 2026-12-22). Other signs scale with their mesh
/// until setup measures them.
const DAB_PX: [f32; 4] = [15.0, 20.5, 29.5, 43.5];
const DAB_MESH_W: f32 = 884.0;
/// Grid cells across the smallest dab (so its radius is 2 cells).
const CELLS_PER_DAB: f32 = 4.0;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NeonSetup {
    pub panel: NeonPanel,
    /// Width on screen of one dab of each brush size (its bright core), smallest first.
    pub dab_px: [f32; 4],
    /// Dab height / width on screen: above 1 when the sign's texture pixels are taller
    /// than wide (the small rectangle's are about 1.2).
    pub stretch: f32,
    /// Whether `dab_px` and `stretch` were measured on this sign (else scaled guesses).
    pub measured: bool,
    /// Where a dab lands relative to the click, screen px (measured with the sizes).
    #[serde(default)]
    pub offset_px: [f32; 2],
}

impl NeonSetup {
    /// A sign just found on screen, with brush sizes guessed from its size.
    pub fn guess(panel: NeonPanel, mesh: ScreenRect) -> NeonSetup {
        let k = mesh.w as f32 / DAB_MESH_W;
        NeonSetup { panel, dab_px: DAB_PX.map(|d| d * k), stretch: 1.0, measured: false, offset_px: [0.0; 2] }
    }

    /// Frames on this sign: 1 for a static sign.
    pub fn frames(&self) -> usize {
        self.panel.frames.len().max(1)
    }

    pub fn animated(&self) -> bool {
        !self.panel.frames.is_empty()
    }

    /// The planning grid over `mesh`.
    pub fn grid(&self, mesh: ScreenRect) -> Grid {
        let cell = (self.dab_px[0] / CELLS_PER_DAB).max(1.0);
        let stretch = self.stretch.clamp(0.5, 2.0);
        let w = (mesh.w as f32 / cell).round().max(1.0) as usize;
        let h = (mesh.h as f32 / (cell * stretch)).round().max(1.0) as usize;
        let radii = self.dab_px.map(|d| d / 2.0 / cell);
        Grid { mesh, w, h, cell, stretch, brushes: NeonBrushes { radii }, offset: self.offset_px }
    }

    pub fn describe(&self) -> String {
        let kind = if self.animated() { format!("animated, {} frames", self.frames()) } else { "static".into() };
        let sizes = if self.measured { "brush sizes measured" } else { "brush sizes not measured yet" };
        format!("Neon sign ({kind}), {sizes}")
    }
}

/// Planning grid: `w` x `h` cells over the mesh, `cell` screen px across and
/// `cell * stretch` down, so a round brush stays round in cells.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Grid {
    pub mesh: ScreenRect,
    pub w: usize,
    pub h: usize,
    pub cell: f32,
    pub stretch: f32,
    pub brushes: NeonBrushes,
    /// Where a dab lands relative to the click (clicks aim the other way).
    pub offset: [f32; 2],
}

impl Grid {
    /// Screen pixel to click for a dab centred on grid position `p` (plans put cell
    /// centres at whole numbers), kept on the sign.
    pub fn point(&self, p: [f32; 2]) -> (i32, i32) {
        let sx = self.mesh.w as f32 / self.w as f32;
        let sy = self.mesh.h as f32 / self.h as f32;
        let x = ((p[0] + 0.5) * sx - 0.5 - self.offset[0]).round() as i32;
        let y = ((p[1] + 0.5) * sy - 0.5 - self.offset[1]).round() as i32;
        (self.mesh.x + x.clamp(0, self.mesh.w - 1), self.mesh.y + y.clamp(0, self.mesh.h - 1))
    }

    /// A length in cells (across) in screen px.
    pub fn px(&self, cells: f32) -> f32 {
        cells * self.mesh.w as f32 / self.w as f32
    }

    /// The sign's shape on screen (width / height).
    pub fn aspect(&self) -> f32 {
        self.mesh.w as f32 / self.mesh.h.max(1) as f32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn panel(frames: usize) -> NeonPanel {
        let r = ScreenRect { x: 0, y: 0, w: 1, h: 1 };
        NeonPanel {
            frames: (0..frames as i32).map(|i| (i, 0)).collect(),
            copy_previous: (frames > 0).then_some((0, 0)),
            tools: [(0, 0); 3],
            sizes: [(0, 0); 4],
            hex: (0, 0),
            preview: r,
            bounds: r,
        }
    }

    #[test]
    fn the_grid_keeps_brushes_round_on_a_stretched_sign() {
        let mesh = ScreenRect { x: 540, y: 360, w: 900, h: 520 };
        let mut s = NeonSetup::guess(panel(3), mesh);
        s.stretch = 1.2;
        let g = s.grid(mesh);
        assert!((g.brushes.radii[0] - 2.0).abs() < 1e-3);
        // Cells are 1.2x taller than wide, so fewer of them fit down the sign.
        let cell_h = mesh.h as f32 / g.h as f32;
        let cell_w = mesh.w as f32 / g.w as f32;
        assert!((cell_h / cell_w - 1.2).abs() < 0.03, "{cell_w} x {cell_h}");
        // Cell centres, kept on the sign.
        let (x0, y0) = g.point([0.0, 0.0]);
        assert!((541..=544).contains(&x0) && (361..=365).contains(&y0), "{x0},{y0}");
        assert_eq!(g.point([g.w as f32 + 5.0, g.h as f32 + 5.0]), (1439, 879));
        let (x1, y1) = g.point([10.0, 10.0]);
        s.offset_px = [2.0, -1.0];
        assert_eq!(s.grid(mesh).point([10.0, 10.0]), (x1 - 2, y1 + 1));
        assert_eq!((s.frames(), s.animated()), (3, true));
        assert_eq!(NeonSetup::guess(panel(0), mesh).frames(), 1);
    }
}
