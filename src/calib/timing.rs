// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! How long the game needs to register mouse events: between strokes (move, press,
//! release) and at each corner of a held-down stroke.

use super::probe;
use super::session::Session;
use anyhow::Result;

const DELAYS: [f32; 6] = [8.0, 16.0, 30.0, 50.0, 75.0, 110.0];
/// Waits are set this much above the fastest passing delay.
const SAFETY: f32 = 1.5;
const FALLBACK_MS: f32 = 150.0;

/// Fastest delay from which every slower delay also passed.
fn fastest_reliable(results: &[(f32, bool)]) -> Option<f32> {
    let mut best = None;
    for &(d, ok) in results.iter().rev() {
        if !ok {
            break;
        }
        best = Some(d);
    }
    best
}

fn conclude(s: &mut Session, results: &[(f32, bool)], what: &str) -> f32 {
    match fastest_reliable(results) {
        Some(d) => {
            let ms = (d * SAFETY).max(10.0);
            s.say(format!("  => {what}: {ms:.0} ms"));
            ms
        }
        None => {
            s.say(format!("  => {what}: no delay was reliable, using {FALLBACK_MS:.0} ms"));
            FALLBACK_MS
        }
    }
}

/// Rows of 8 dabs, each with a different wait after move, press and release.
/// Fails if a dab is missing or two dabs got joined by a streak.
pub fn between_strokes(s: &mut Session, size: f32, radius: f32, wiggle: bool) -> Result<f32> {
    s.size(size)?;
    let mut results = Vec::new();
    for (k, &delay) in DELAYS.iter().enumerate() {
        s.color(s.test_color(k))?;
        let y = 0.50 + 0.036 * k as f32;
        let pts: Vec<(i32, i32)> = (0..8).map(|j| s.probe.pt(0.1 + 0.1 * j as f32, y)).collect();
        let mask = s.changes(|d| pts.iter().try_for_each(|&p| probe::dab(d, p, delay, wiggle)))?;
        let local: Vec<(f32, f32)> = pts.iter().map(|&p| s.probe.local(p)).collect();
        let dabs = local.iter().all(|&p| mask.any_near(p, radius + 1.5));
        let streaks = local.windows(2).any(|w| mask.any_near(((w[0].0 + w[1].0) / 2.0, (w[0].1 + w[1].1) / 2.0), 1.5));
        let ok = dabs && !streaks;
        s.say(format!("  {delay:>3.0} ms: {}", if ok { "ok" } else if !dabs { "dabs missing" } else { "dabs joined" }));
        s.mark(local[7], ok);
        results.push((delay, ok));
    }
    Ok(conclude(s, &results, "wait between strokes"))
}

/// Zigzag strokes with a different wait at each corner. Fails if a corner got cut.
pub fn corners(s: &mut Session, size: f32, radius: f32) -> Result<f32> {
    s.size(size)?;
    let mut results = Vec::new();
    for (k, &delay) in DELAYS.iter().enumerate() {
        s.color(s.test_color(k + 1))?;
        let y = 0.74 + 0.04 * k as f32;
        let pts: Vec<(i32, i32)> =
            (0..11).map(|j| s.probe.pt(0.08 + 0.084 * j as f32, y + if j % 2 == 0 { -0.012 } else { 0.012 })).collect();
        let mask = s.changes(|d| probe::drag(d, &pts, 120.0, delay))?;
        let local: Vec<(f32, f32)> = pts.iter().map(|&p| s.probe.local(p)).collect();
        let corners_ok = local.iter().all(|&p| mask.any_near(p, radius + 1.5));
        let lines_ok = local.windows(2).all(|w| mask.coverage(w[0], w[1], radius + 1.0) >= 0.9);
        let ok = corners_ok && lines_ok;
        s.say(format!("  {delay:>3.0} ms: {}", if ok { "ok" } else { "corners cut" }));
        s.mark(local[10], ok);
        results.push((delay, ok));
    }
    Ok(conclude(s, &results, "wait per stroke corner"))
}

#[cfg(test)]
mod tests {
    use super::fastest_reliable;

    #[test]
    fn picks_fastest_reliable() {
        assert_eq!(fastest_reliable(&[(8.0, false), (16.0, true), (30.0, true)]), Some(16.0));
        assert_eq!(fastest_reliable(&[(8.0, true), (16.0, false), (30.0, true)]), Some(30.0));
        assert_eq!(fastest_reliable(&[(8.0, true), (16.0, true), (30.0, false)]), None);
    }
}
