// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! Maps plan canvas pixels onto the canvas box on screen. Marks land a little away from
//! the clicked point (`MARK_OFFSET_PX`, measured), so the clicks aim that much the
//! other way.

use crate::game::rect::ScreenRect;
use rustpainter_core::brushes::MARK_OFFSET_PX;
use rustpainter_core::geom::Pt;

pub struct CanvasMap {
    screen: ScreenRect,
    sx: f32,
    sy: f32,
}

impl CanvasMap {
    pub fn new(screen: ScreenRect, plan_w: usize, plan_h: usize) -> Self {
        Self { screen, sx: screen.w as f32 / plan_w as f32, sy: screen.h as f32 / plan_h as f32 }
    }

    /// Screen pixel to click for a mark centred on plan pixel `p` (kept on the canvas, as
    /// a press off it may not paint).
    pub fn point(&self, p: Pt) -> (i32, i32) {
        let x = ((p[0] + 0.5) * self.sx - 0.5 - MARK_OFFSET_PX[0]).round() as i32;
        let y = ((p[1] + 0.5) * self.sy - 0.5 - MARK_OFFSET_PX[1]).round() as i32;
        (self.screen.x + x.clamp(0, self.screen.w - 1), self.screen.y + y.clamp(0, self.screen.h - 1))
    }

    /// The canvas box on screen.
    pub fn screen(&self) -> ScreenRect {
        self.screen
    }

    /// A plan length (e.g. a brush radius) in screen pixels.
    pub fn radius(&self, r: f32) -> f32 {
        r * (self.sx + self.sy) / 2.0
    }
}

/// Splits segments longer than `max` px (0 = never) into equal pieces.
pub fn subdivide(pts: &[(i32, i32)], max: f32) -> Vec<(i32, i32)> {
    let mut out = vec![pts[0]];
    for w in pts.windows(2) {
        let (a, b) = (w[0], w[1]);
        let len = (((b.0 - a.0).pow(2) + (b.1 - a.1).pow(2)) as f32).sqrt();
        let n = if max > 0.0 { (len / max).ceil().max(1.0) as i32 } else { 1 };
        for k in 1..=n {
            let t = k as f32 / n as f32;
            out.push((a.0 + ((b.0 - a.0) as f32 * t).round() as i32, a.1 + ((b.1 - a.1) as f32 * t).round() as i32));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_corners_and_scales() {
        let m = CanvasMap::new(ScreenRect { x: 100, y: 50, w: 800, h: 800 }, 400, 400);
        // Pixel centres (2 screen px per plan pixel: 0.5, 400.5, 798.5 from the corner),
        // aimed against where marks land, kept on the canvas.
        let aim = |x: f32, y: f32| (100 + (x - MARK_OFFSET_PX[0]).round().clamp(0.0, 799.0) as i32, 50 + (y - MARK_OFFSET_PX[1]).round().clamp(0.0, 799.0) as i32);
        assert_eq!(m.point([0.0, 0.0]), aim(0.5, 0.5));
        assert_eq!(m.point([200.0, 100.0]), aim(400.5, 200.5));
        assert_eq!(m.point([399.0, 399.0]), aim(798.5, 798.5));
        assert_eq!(m.radius(3.0), 6.0);
    }

    #[test]
    fn subdivides_long_segments() {
        let pts = subdivide(&[(0, 0), (100, 0)], 30.0);
        assert_eq!(pts, vec![(0, 0), (25, 0), (50, 0), (75, 0), (100, 0)]);
        assert_eq!(subdivide(&[(0, 0), (100, 0)], 0.0), vec![(0, 0), (100, 0)]);
        assert_eq!(subdivide(&[(5, 5)], 10.0), vec![(5, 5)]);
    }
}
