// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! Reads the neon sign editor's control panel off a screenshot: whether it is the neon
//! editor at all, how many frames the sign has, and where every control is.
//!
//! Everything is measured from the colour picker's hue strip (see `strip`). Its height sets
//! the UI scale, and the panel is a fixed stack, so each control sits at a fixed offset from
//! the strip, counted in strip heights. Two checks then make it neon: the brush row shows
//! exactly 4 round dots growing in size (the regular editor has its sliders there), and a
//! long green COPY PREVIOUS FRAME bar marks an animated sign, whose frame buttons get counted.

pub(super) mod strip;

use super::rect::ScreenRect;
use image::RgbImage;
use serde::{Deserialize, Serialize};
use strip::{px, runs, Strip};

// Offsets in hue-strip heights from the strip's centre column (x) and top row (y), measured
// on 2560x1440 captures and checked on a 2000-wide one.
const FRAMES_Y: f32 = -1.899;
const COPY_Y: f32 = -1.6426;
/// Centre of the frame row and of the COPY PREVIOUS FRAME bar (which reaches 0.82 either side).
const SLOT_X: f32 = -0.3782;
/// Gap between neighbouring frame buttons, tools and brush sizes.
const STEP: f32 = 0.2051;
const TOOLS_Y: f32 = -1.0657;
const TOOL0_X: f32 = -0.5833;
const SIZES_Y: f32 = -0.4888;
const SIZE0_X: f32 = -0.6859;
const HEX: (f32, f32) = (0.2372, 0.8862);
/// Preview swatch: left, top, right, bottom; read `INSET` inside its edges.
const PREVIEW: (f32, f32, f32, f32) = (0.0946, 0.0, 0.3798, 0.7596);
const INSET: f32 = 0.01;
/// The panel's section boxes: left and right edges, top (with and without FRAMES), bottom.
const PANEL_X: (f32, f32) = (-1.2484, 0.4952);
const TOP_ANIMATED: f32 = -2.266;
const TOP_STATIC: f32 = -1.436;
const BOTTOM: f32 = 1.0513;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NeonPanel {
    /// Frame number buttons, left to right (empty on a static sign).
    pub frames: Vec<(i32, i32)>,
    /// The COPY PREVIOUS FRAME button (animated signs only).
    pub copy_previous: Option<(i32, i32)>,
    /// Brush, eraser, eyedropper.
    pub tools: [(i32, i32); 3],
    /// The 4 brush sizes, smallest first.
    pub sizes: [(i32, i32); 4],
    /// The hex text box.
    pub hex: (i32, i32),
    /// Inside of the current-colour preview swatch.
    pub preview: ScreenRect,
    /// The panel area in use (frames/tools down to the colour picker), for keeping other things clear of it.
    pub bounds: ScreenRect,
}

impl NeonPanel {
    /// The panel's size unit in pixels: the hue strip's height (about 312 at 1440p).
    pub fn unit(&self) -> f32 {
        self.bounds.w as f32 / (PANEL_X.1 - PANEL_X.0)
    }
}

/// Reads the neon editor's panel off a full-screen screenshot; None if this isn't the neon editor
/// (the regular sign editor must give None).
pub fn detect(shot: &RgbImage) -> Option<NeonPanel> {
    let s = strip::find(shot)?;
    let sizes = brush_sizes(shot, &s)?;
    let animated = copy_bar(shot, &s);
    let frames = if animated { frame_buttons(shot, &s)? } else { Vec::new() };
    let (px0, py0) = s.at(PREVIEW.0 + INSET, PREVIEW.1 + INSET);
    let (px1, py1) = s.at(PREVIEW.2 - INSET, PREVIEW.3 - INSET);
    let (bx0, by0) = s.at(PANEL_X.0, if animated { TOP_ANIMATED } else { TOP_STATIC });
    let (bx1, by1) = s.at(PANEL_X.1, BOTTOM);
    Some(NeonPanel {
        frames,
        copy_previous: animated.then(|| s.at(SLOT_X, COPY_Y)),
        tools: [0, 1, 2].map(|i| s.at(TOOL0_X + i as f32 * STEP, TOOLS_Y)),
        sizes,
        hex: s.at(HEX.0, HEX.1),
        preview: ScreenRect { x: px0, y: py0, w: px1 - px0 + 1, h: py1 - py0 + 1 },
        bounds: ScreenRect { x: bx0, y: by0, w: bx1 - bx0 + 1, h: by1 - by0 + 1 },
    })
}

/// White and pale pixels: frame digits and brush dots.
fn pale(p: [i32; 3]) -> bool {
    p[0].min(p[1]).min(p[2]) >= 150
}

fn button_green(p: [i32; 3]) -> bool {
    p[1] >= 90 && p[1] >= p[0] + 10 && p[1] >= p[2] + 30
}

/// The 4 brush size dots: exactly 4 pale runs across the brush row, where expected, growing.
fn brush_sizes(shot: &RgbImage, s: &Strip) -> Option<[(i32, i32); 4]> {
    let (x0, y) = s.at(SIZE0_X - 0.17, SIZES_Y);
    let x1 = s.at(0.08, 0.0).0;
    let found: Vec<(usize, usize)> = runs((x0..=x1).map(|x| pale(px(shot, x, y))), 0).into_iter().filter(|r| r.1 - r.0 >= 2).collect();
    if found.len() != 4 {
        return None;
    }
    let widths: Vec<f32> = found.iter().map(|r| (r.1 - r.0 + 1) as f32).collect();
    let growing = widths.windows(2).all(|p| p[1] + 2.0 >= p[0]) && widths[3] >= 1.5 * widths[0] && widths[0] >= 0.03 * s.h;
    let mut out = [(0, y); 4];
    for (i, (o, r)) in out.iter_mut().zip(&found).enumerate() {
        let c = x0 as f32 + (r.0 + r.1) as f32 / 2.0;
        if (c - s.xf(SIZE0_X + i as f32 * STEP)).abs() > 0.04 * s.h {
            return None;
        }
        o.0 = c.round() as i32;
    }
    growing.then_some(out)
}

/// Whether the long green COPY PREVIOUS FRAME bar is there (animated signs only).
fn copy_bar(shot: &RgbImage, s: &Strip) -> bool {
    let (xa, xb) = (s.at(SLOT_X - 0.75, 0.0).0, s.at(SLOT_X + 0.75, 0.0).0);
    [-0.05, 0.0, 0.05].iter().all(|d| {
        let y = s.at(0.0, COPY_Y + d).1;
        let green = (xa..=xb).filter(|&x| button_green(px(shot, x, y))).count();
        green * 10 >= (xb - xa + 1) as usize * 8
    })
}

/// The frame number buttons: evenly spaced clusters of digit columns on the frame row. Uses
/// the centred slot positions when the digits sit on them (they do on both known signs).
fn frame_buttons(shot: &RgbImage, s: &Strip) -> Option<Vec<(i32, i32)>> {
    let (xa, ya) = s.at(PANEL_X.0 + 0.05, FRAMES_Y - 0.06);
    let (xb, yb) = s.at(PANEL_X.1 - 0.05, FRAMES_Y + 0.06);
    let found = runs((xa..=xb).map(|x| (ya..=yb).any(|y| pale(px(shot, x, y)))), (0.04 * s.h) as usize);
    let centres: Vec<f32> = found.iter().map(|r| xa as f32 + (r.0 + r.1) as f32 / 2.0).collect();
    let n = centres.len();
    let narrow = found.iter().all(|r| ((r.1 - r.0 + 1) as f32) <= 0.12 * s.h);
    let even = centres.windows(2).all(|p| (p[1] - p[0] - STEP * s.h).abs() <= 0.04 * s.h);
    if !(1..=9).contains(&n) || !narrow || !even {
        return None;
    }
    let y = s.at(0.0, FRAMES_Y).1;
    let slot = |i: usize| s.xf(SLOT_X + (i as f32 - (n - 1) as f32 / 2.0) * STEP);
    let centred = centres.iter().enumerate().all(|(i, &c)| (c - slot(i)).abs() <= 0.05 * s.h);
    Some((0..n).map(|i| ((if centred { slot(i) } else { centres[i] }).round() as i32, y)).collect())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::path::Path;

    /// An editor screenshot, or None (and the test passes untested) where the screenshots
    /// aren't included: the public source leaves them out.
    pub(crate) fn shot(path: &str) -> Option<RgbImage> {
        let file = Path::new(env!("CARGO_MANIFEST_DIR")).join(path);
        if !file.exists() {
            eprintln!("skipped: {path} isn't here");
            return None;
        }
        Some(image::open(file).unwrap().to_rgb8())
    }

    fn near(got: (i32, i32), want: (i32, i32), tol: i32) {
        assert!((got.0 - want.0).abs() <= tol && (got.1 - want.1).abs() <= tol, "got {got:?}, want {want:?}");
    }

    /// Checks a 2560x1440 animated capture against the hand-measured positions.
    fn animated(path: &str, frame_xs: &[i32]) {
        let Some(s) = shot(path) else { return };
        let p = detect(&s).expect("neon panel");
        assert_eq!(p.frames.len(), frame_xs.len());
        frame_xs.iter().zip(&p.frames).for_each(|(&x, &f)| near(f, (x, 216), 6));
        near(p.copy_previous.expect("copy previous"), (2272, 296), 6);
        [2207, 2271, 2335].iter().zip(p.tools).for_each(|(&x, t)| near(t, (x, 476), 6));
        [2175, 2239, 2303, 2367].iter().zip(p.sizes).for_each(|(&x, s)| near(s, (x, 656), 6));
        near(p.hex, (2463, 1084), 6);
        near((p.preview.x, p.preview.y), (2419, 808), 6);
        near((p.preview.x + p.preview.w - 1, p.preview.y + p.preview.h - 1), (2508, 1045), 6);
        near((p.bounds.x, p.bounds.y), (2000, 101), 6);
        near((p.bounds.x + p.bounds.w - 1, p.bounds.y + p.bounds.h - 1), (2543, 1135), 6);
        assert!((p.unit() - 312.0).abs() < 3.0, "unit {}", p.unit());
    }

    #[test]
    fn neon_panel_square_animated_has_5_frames() {
        let xs = [2143, 2207, 2271, 2335, 2399];
        for f in ["capture-animated-brushes", "capture-animated-frame2", "capture-animated-dark-erase"] {
            animated(&format!("docs/neon/{f}.png"), &xs);
        }
    }

    #[test]
    fn neon_panel_small_rect_has_3_frames() {
        for f in ["capture-small-rect-animated", "capture-small-rect-brushes"] {
            animated(&format!("docs/neon/{f}.png"), &[2207, 2271, 2335]);
        }
    }

    #[test]
    fn neon_panel_static_sign_at_2000_wide() {
        let Some(s) = shot("docs/neon/square-static-2000.png") else { return };
        let p = detect(&s).expect("neon panel");
        assert!(p.frames.is_empty() && p.copy_previous.is_none());
        [1731, 1781, 1831].iter().zip(p.tools).for_each(|(&x, t)| near(t, (x, 271), 5));
        [1706, 1756, 1806, 1857].iter().zip(p.sizes).for_each(|(&x, s)| near(s, (x, 412), 5));
        near(p.hex, (1931, 748), 5);
        near((p.preview.x, p.preview.y), (1897, 532), 5);
        near((p.bounds.x, p.bounds.y), (1568, 181), 5);
        near((p.bounds.x + p.bounds.w - 1, p.bounds.y + p.bounds.h - 1), (1994, 789), 5);
    }

    #[test]
    fn neon_panel_regular_editor_is_not_neon() {
        // Fixed copies: setup/screen.png is whatever sign was set up last.
        for f in ["docs/neon/regular-editor-wooden.png", "docs/neon/regular-editor-vertical.png"] {
            if let Some(s) = shot(f) {
                assert_eq!(detect(&s), None, "{f}");
            }
        }
    }
}
