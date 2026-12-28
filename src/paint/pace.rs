// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! Keeps strokes in step with the game. Rust reads the mouse once per frame, so when it
//! runs slower than it did during calibration, waits that were long enough then drop dabs
//! and cut the corners of long strokes. Now and then the painter moves the brush outline
//! over the canvas (button up, so nothing is painted), counts how often the picture
//! changes, and lengthens the waits to suit. They never go below the calibrated ones.

use crate::game::driver::Driver;
use crate::game::rect::ScreenRect;
use anyhow::Result;
use rustpainter_core::profile::TimingCfg;
use rustpainter_winio::capture;
use std::time::Instant;

/// Frames each wait around a stroke lasts, and the wait at each corner: what calibration's
/// waits (12 and 45 ms) come to at 60 frames a second, where they paint reliably.
const EDGE_FRAMES: f32 = 0.7;
const CORNER_FRAMES: f32 = 2.6;
/// How long one look at the frame rate takes, and how often to look again.
const LOOK_MS: f64 = 500.0;
const LOOK_EVERY_S: f64 = 45.0;
/// The outline goes back and forth this far (screen px), this much at a time.
const TRAVEL: i32 = 40;
const STEP: i32 = 4;
/// Room around the path for the outline itself.
const MARGIN: i32 = 24;
/// Fewer changes than this say nothing about the frame rate.
const MIN_CHANGES: usize = 5;
/// When nearly every photo differs, the game draws faster than photos can be taken.
const NEARLY_ALL: f32 = 0.9;
/// Slower than this (ms) is a stall rather than a frame rate.
const MAX_FRAME_MS: f32 = 200.0;
/// A change in frame time smaller than this isn't worth mentioning again.
const WORTH_SAYING: f32 = 0.2;

pub struct Pace {
    calibrated: TimingCfg,
    now: TimingCfg,
    looked: Option<Instant>,
    said_ms: f32,
}

impl Pace {
    pub fn new(calibrated: &TimingCfg) -> Self {
        Self { calibrated: calibrated.clone(), now: calibrated.clone(), looked: None, said_ms: 0.0 }
    }

    pub fn timing(&self) -> &TimingCfg {
        &self.now
    }

    /// Looks at the frame rate again when it's time to, and adjusts the waits. Returns
    /// what to tell the user when they changed noticeably.
    pub fn keep_up(&mut self, d: &mut Driver, canvas: ScreenRect) -> Result<Option<String>> {
        if self.looked.is_some_and(|t| t.elapsed().as_secs_f64() < LOOK_EVERY_S) {
            return Ok(None);
        }
        let photos = watch(d, canvas)?;
        self.looked = Some(Instant::now());
        Ok(self.adjust(frame_ms(&photos)))
    }

    /// `frame`: ms per frame, or None when the game is too fast (or the outline too faint)
    /// to tell, which leaves the waits as they are.
    fn adjust(&mut self, frame: Option<f32>) -> Option<String> {
        let ms = frame?;
        self.now = paced(&self.calibrated, ms);
        let slowed = self.now.vertex_ms > self.calibrated.vertex_ms;
        if !slowed || (ms - self.said_ms).abs() <= WORTH_SAYING * self.said_ms {
            return None;
        }
        self.said_ms = ms;
        Some(format!(
            "Rust is running at about {:.0} frames a second, so strokes are slowed down to make sure they all land.",
            1000.0 / ms
        ))
    }
}

/// The calibrated waits, lengthened where the game's frames are too long for them.
fn paced(calibrated: &TimingCfg, frame_ms: f32) -> TimingCfg {
    let mut t = calibrated.clone();
    let edge = EDGE_FRAMES * frame_ms;
    t.travel_ms = t.travel_ms.max(edge);
    t.down_ms = t.down_ms.max(edge);
    t.up_ms = t.up_ms.max(edge);
    t.vertex_ms = t.vertex_ms.max(CORNER_FRAMES * frame_ms);
    t
}

/// Moves the outline about and photographs it: when each photo was taken (ms), and
/// whether it differs from the one before.
fn watch(d: &mut Driver, canvas: ScreenRect) -> Result<Vec<(f64, bool)>> {
    let (cx, cy) = canvas.at(0.5, 0.5);
    let left = (cx - TRAVEL / 2 - MARGIN).max(canvas.x);
    let top = (cy - MARGIN).max(canvas.y);
    let right = (cx + TRAVEL / 2 + MARGIN).min(canvas.x + canvas.w);
    let bottom = (cy + MARGIN).min(canvas.y + canvas.h);
    let (w, h) = ((right - left).max(1) as u32, (bottom - top).max(1) as u32);

    let started = Instant::now();
    let mut photos = Vec::new();
    let mut before = None;
    let steps = TRAVEL / STEP;
    for k in 0.. {
        let at = started.elapsed().as_secs_f64() * 1000.0;
        if at >= LOOK_MS {
            break;
        }
        // 0, 1, .. steps, .. 1, 0, 1, ..: there and back.
        let phase = k % (2 * steps);
        let along = if phase <= steps { phase } else { 2 * steps - phase };
        d.move_to((cx - TRAVEL / 2 + along * STEP, cy))?;
        d.wait(2.0)?;
        let photo = capture::capture_rect(left, top, w, h)?;
        photos.push((at, before.as_ref().is_some_and(|b| *b != photo)));
        before = Some(photo);
    }
    Ok(photos)
}

/// Milliseconds per frame, from how often the picture changed.
fn frame_ms(photos: &[(f64, bool)]) -> Option<f32> {
    let changes: Vec<f64> = photos.iter().filter(|p| p.1).map(|p| p.0).collect();
    if changes.len() < MIN_CHANGES || changes.len() as f32 >= NEARLY_ALL * (photos.len() - 1) as f32 {
        return None;
    }
    let ms = ((changes[changes.len() - 1] - changes[0]) / (changes.len() - 1) as f64) as f32;
    (ms > 0.0 && ms <= MAX_FRAME_MS).then_some(ms)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn calibrated() -> TimingCfg {
        TimingCfg { travel_ms: 12.0, down_ms: 12.0, up_ms: 12.0, vertex_ms: 45.0, max_segment_px: 0.0, color_switch: 0.6, brush_switch: 0.6, kind_switch: 0.15, opacity_switch: 0.6 }
    }

    /// Photos every `every` ms of a game drawing a frame every `frame` ms.
    fn photos(every: f64, frame: f64) -> Vec<(f64, bool)> {
        let mut last = 0;
        (0..)
            .map(|k| k as f64 * every)
            .take_while(|t| *t < LOOK_MS)
            .map(|t| {
                let n = (t / frame) as i64;
                (t, std::mem::replace(&mut last, n) != n)
            })
            .collect()
    }

    #[test]
    fn counts_the_games_frames() {
        for frame in [25.0, 35.0, 50.0] {
            let ms = frame_ms(&photos(6.0, frame)).expect("a frame rate");
            assert!((ms - frame as f32).abs() < 1.5, "{ms} for {frame}");
        }
        // Every photo different: the game outruns the photos. None different: no outline.
        assert_eq!(frame_ms(&photos(16.0, 5.0)), None);
        assert_eq!(frame_ms(&photos(6.0, 10_000.0)), None);
        assert_eq!(frame_ms(&[]), None);
    }

    #[test]
    fn waits_grow_with_slow_frames_only() {
        let c = calibrated();
        let fast = paced(&c, 1000.0 / 60.0);
        assert_eq!((fast.travel_ms, fast.down_ms, fast.up_ms, fast.vertex_ms), (12.0, 12.0, 12.0, 45.0));
        // 29 frames a second: a dab and a corner each get at least two whole frames.
        let slow = paced(&c, 35.0);
        assert!(slow.travel_ms + slow.down_ms + slow.up_ms > 70.0 && slow.vertex_ms > 70.0, "{slow:?}");
        assert_eq!(slow.color_switch, c.color_switch);
    }

    #[test]
    fn speaks_up_once_and_recovers() {
        let mut p = Pace::new(&calibrated());
        assert!(p.adjust(None).is_none() && p.adjust(Some(16.7)).is_none());
        assert!(p.adjust(Some(35.0)).is_some_and(|s| s.contains("29 frames")));
        assert!(p.adjust(Some(37.0)).is_none());
        // Can't tell: keep the slower waits. Fast again: back to the calibrated ones.
        assert!(p.adjust(None).is_none() && p.timing().vertex_ms > 90.0);
        assert!(p.adjust(Some(16.0)).is_none());
        assert_eq!(p.timing().vertex_ms, 45.0);
    }
}
