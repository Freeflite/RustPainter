// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! Turns calibration measurements into a profile, a report and an annotated image.

use super::session::Calibration;
use crate::imgdraw;
use anyhow::Result;
use image::RgbImage;
use rustpainter_core::profile::Profile;
use std::fs;
use std::path::Path;

/// `base` with everything calibration measured filled in.
///
/// The plan's grid cell is one canvas pixel. SIZE is the dot's width in canvas pixels:
/// each step up in SIZE widens a dab by one of them (the measured slope), and SIZE 1 is a
/// one-pixel dot. Small dots measure a few px wider on screen because the display softens
/// them, a constant fringe every dab shows, so the mapping uses the slope and drops that
/// offset. Brush radii are in cells (0.5 = SIZE 1); the SIZE mapping is in screen pixels.
pub fn apply(base: &Profile, c: &Calibration) -> Profile {
    let mut p = base.clone();
    p.name = "Calibrated on this PC (rustpainter calibrate)".into();
    let cell = (2.0 * c.size.scale).max(1.0);
    p.canvas.cell_px = cell;
    p.canvas.width = (c.canvas.w as f32 / cell).round().max(1.0) as u32;
    p.canvas.height = (c.canvas.h as f32 / cell).round().max(1.0) as u32;
    p.brush.size_scale = c.size.scale;
    p.brush.size_offset = 0.0;
    p.brush.min_size = c.size.smallest_size;
    if let Some(builds) = c.opacity_builds_up {
        p.brush.opacity_builds_up = builds;
    }
    let biggest_useful = c.canvas.w.min(c.canvas.h) as f32 / 14.0;
    let biggest_px = biggest_useful.min(c.size.largest_radius.max(c.size.smallest_radius));
    let dot = 0.5 * c.size.smallest_size.max(1.0);
    p.brush.radii = radius_ladder(dot, (biggest_px / cell).max(dot));
    p.timing.travel_ms = c.edge_ms;
    p.timing.down_ms = c.edge_ms;
    p.timing.up_ms = c.edge_ms;
    p.timing.vertex_ms = c.vertex_ms;
    p.timing.max_segment_px = if c.max_segment_px > 0.0 { c.max_segment_px / cell } else { 0.0 };
    p.timing.color_switch = c.color_switch_s;
    p.timing.brush_switch = c.brush_switch_s;
    p.ui.hex_prefix = c.hex_prefix.clone();
    p.ui.dab_wiggle = c.size.wiggle;
    p
}

/// Brush radii from the smallest dab up to `max`, each about 1.6x the last.
fn radius_ladder(min: f32, max: f32) -> Vec<f32> {
    let mut out = Vec::new();
    let mut r = min.max(0.5);
    while r < max * 0.8 {
        out.push((r * 10.0).round() / 10.0);
        r *= 1.6;
    }
    out.push((max * 10.0).round() / 10.0);
    out
}

pub fn write_profile(p: &Profile, path: &Path) -> Result<()> {
    let header = "# Written by `rustpainter calibrate`. Re-run calibration after changing resolution,\n\
                  # UI scale or graphics settings. Plan cells are canvas pixels (cell_px screen px\n\
                  # each); SIZE = dot width in canvas pixels. Only the SIZE mapping is in screen\n\
                  # pixels.\n\n";
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    fs::write(path, format!("{header}{}", toml::to_string_pretty(p)?))?;
    Ok(())
}

/// The final canvas screenshot with every tested point circled: green = passed, red = failed.
pub fn annotate(snap: &RgbImage, c: &Calibration) -> RgbImage {
    let mut img = snap.clone();
    for m in &c.marks {
        let color = if m.ok { imgdraw::GREEN } else { imgdraw::RED };
        imgdraw::circle(&mut img, m.at.0, m.at.1, 9.0, color);
        imgdraw::circle(&mut img, m.at.0, m.at.1, 10.0, color);
    }
    img
}

#[cfg(test)]
mod tests {
    use super::radius_ladder;

    #[test]
    fn ladder_spans_range() {
        let l = radius_ladder(1.0, 50.0);
        assert_eq!(l[0], 1.0);
        assert_eq!(*l.last().unwrap(), 50.0);
        assert!(l.windows(2).all(|w| w[1] > w[0]));
    }
}
