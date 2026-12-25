// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! Does opacity build up within one stroke (overlapping dabs adding up, like spray
//! paint), or does a stroke stop at the brush opacity? Soft glows depend on it.
//!
//! Paints a full-opacity reference dab, one low-opacity dab and one low-opacity stroke,
//! then compares how far each moved the canvas toward the paint colour. Screenshots
//! (especially with HDR) don't map colours linearly, but they keep the order, which is
//! all this needs.

use super::probe;
use super::session::Session;
use anyhow::Result;
use image::RgbImage;

const TEST_OPACITY: f32 = 0.3;
const RADIUS_PX: f32 = 7.0;
/// The stroke must reach this much further toward full paint than a single dab.
const BUILD_UP_MARGIN: f32 = 0.15;
/// A full-opacity dab must change the screen at least this much to compare against.
const MIN_VISIBLE_CHANGE: f32 = 30.0;

/// Largest channel change of the 5x5 average around `p` between two canvas images.
fn change_at(before: &RgbImage, after: &RgbImage, p: (f32, f32)) -> f32 {
    let avg = |img: &RgbImage| {
        let mut s = [0f32; 3];
        let mut n = 0.0f32;
        for dy in -2..=2 {
            for dx in -2..=2 {
                let (x, y) = (p.0 as i64 + dx, p.1 as i64 + dy);
                if x >= 0 && y >= 0 && (x as u32) < img.width() && (y as u32) < img.height() {
                    let q = img.get_pixel(x as u32, y as u32).0;
                    (0..3).for_each(|k| s[k] += q[k] as f32);
                    n += 1.0;
                }
            }
        }
        s.map(|v| v / n.max(1.0))
    };
    let (a, b) = (avg(before), avg(after));
    (0..3).map(|k| (a[k] - b[k]).abs()).fold(0.0, f32::max)
}

/// Some(true) if overlapping dabs in one stroke build opacity up, Some(false) if a
/// stroke stops at the set opacity, None if the marks were too faint to tell.
pub fn builds_up(s: &mut Session, size_for_radius: impl Fn(f32) -> f32) -> Result<Option<bool>> {
    s.size(size_for_radius(RADIUS_PX))?;
    s.color(s.test_color(0))?;
    let y = 0.455;
    let (full, dab, a, b) = (s.probe.pt(0.15, y), s.probe.pt(0.30, y), s.probe.pt(0.45, y), s.probe.pt(0.80, y));
    let mid = ((a.0 + b.0) / 2, a.1);

    s.ctl.set_opacity(s.d, 1.0)?;
    let (b0, a0) = s.probe.before_after(s.d, |d| probe::dab(d, full, 100.0, false))?;
    let m_full = change_at(&b0, &a0, s.probe.local(full));

    s.ctl.set_opacity(s.d, TEST_OPACITY)?;
    let (b1, a1) = s.probe.before_after(s.d, |d| probe::dab(d, dab, 100.0, false))?;
    let (b2, a2) = s.probe.before_after(s.d, |d| probe::drag(d, &[a, b], 100.0, 100.0))?;
    s.ctl.set_opacity(s.d, 1.0)?;

    if m_full < MIN_VISIBLE_CHANGE {
        s.say(format!("  the full-opacity test dab barely showed ({m_full:.0}); can't tell, keeping the default"));
        s.mark(s.probe.local(full), false);
        return Ok(None);
    }
    let r_dab = change_at(&b1, &a1, s.probe.local(dab)) / m_full;
    let r_stroke = change_at(&b2, &a2, s.probe.local(mid)) / m_full;
    if r_dab <= 0.02 && r_stroke <= 0.02 {
        s.say("  the low-opacity marks didn't show at all; can't tell, keeping the default");
        s.mark(s.probe.local(mid), false);
        return Ok(None);
    }
    let builds = r_stroke > r_dab + BUILD_UP_MARGIN;
    s.say(format!(
        "  opacity {TEST_OPACITY}: one dab got {:.0}% of the way to full paint, a stroke {:.0}% => {}",
        r_dab * 100.0,
        r_stroke * 100.0,
        if builds { "strokes build up (like spray)" } else { "strokes stop at the set opacity" }
    ));
    s.mark(s.probe.local(mid), true);
    Ok(Some(builds))
}
