// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! Where the picture sits in each frame of a preset: offset, turn, scale, shown or not,
//! colour shift and how much of it is drawn. Every preset loops back to frame 0.

use super::Preset;
use std::f32::consts::PI;

/// Per-frame placement of the picture.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Key {
    /// Offset as a fraction of the canvas width (positive moves right).
    pub dx: f32,
    /// Offset as a fraction of the canvas height (positive moves down).
    pub dy: f32,
    /// Clockwise turn about the canvas centre, in degrees.
    pub angle_deg: f32,
    /// Horizontal scale about the canvas centre; negative mirrors.
    pub sx: f32,
    /// Vertical scale about the canvas centre; negative mirrors.
    pub sy: f32,
    /// False for a dark (empty) frame.
    pub visible: bool,
    /// Hue shift of lit pixels, in degrees.
    pub hue_deg: f32,
    /// How much of the picture is shown, 0..1, as a left-to-right wipe.
    pub reveal: f32,
    /// Whatever moves off one edge comes back on the opposite edge.
    pub wrap: bool,
}

impl Default for Key {
    fn default() -> Self {
        Key { dx: 0.0, dy: 0.0, angle_deg: 0.0, sx: 1.0, sy: 1.0, visible: true, hue_deg: 0.0, reveal: 1.0, wrap: false }
    }
}

/// How far the shake preset moves the picture sideways, as a fraction of the width.
const SHAKE: f32 = 0.03;
/// How high the bounce preset lifts the picture, as a fraction of the height.
const BOUNCE: f32 = 0.12;

/// The placement for each of the `n` frames of preset `p`.
pub fn keys(p: Preset, n: usize) -> Vec<Key> {
    (0..n).map(|k| key_at(p, k, n)).collect()
}

/// The placement for frame `k` of `n`. Moving presets follow a smooth formula of
/// `t = k / n`, so `k = n` lands back on frame 0; the others repeat every `n` frames.
pub(crate) fn key_at(p: Preset, k: usize, n: usize) -> Key {
    let n = n.max(1);
    let t = k as f32 / n as f32;
    let step = k % n;
    let turn = 2.0 * PI * t;
    let base = Key::default();
    let scroll = |dx: f32, dy: f32| Key { dx, dy, wrap: true, ..base };
    match p {
        Preset::Still | Preset::WordByWord => base,
        Preset::Flicker => Key { visible: step != n - 1, ..base },
        Preset::DrawOn | Preset::Typewriter => Key { reveal: (step + 1) as f32 / n as f32, ..base },
        Preset::Pulse => {
            let s = 0.86 + 0.14 * turn.cos();
            Key { sx: s, sy: s, ..base }
        }
        Preset::GrowIn => {
            let s = (step + 1) as f32 / n as f32;
            Key { sx: s, sy: s, ..base }
        }
        Preset::Flip => Key { sx: turn.cos(), ..base },
        Preset::Spin => Key { angle_deg: 360.0 * t, ..base },
        Preset::Wobble => Key { angle_deg: 12.0 * turn.sin(), ..base },
        Preset::ScrollLeft => scroll(-t, 0.0),
        Preset::ScrollRight => scroll(t, 0.0),
        Preset::ScrollUp => scroll(0.0, -t),
        Preset::ScrollDown => scroll(0.0, t),
        Preset::ScrollDiagonal => scroll(-t, -t),
        Preset::Bounce => Key { dy: -BOUNCE * (PI * t).sin().abs(), ..base },
        Preset::Shake => {
            // Frame 0 centred, then side to side, so the loop never repeats a position.
            let dx = match step {
                0 => 0.0,
                s if s % 2 == 1 => SHAKE,
                _ => -SHAKE,
            };
            Key { dx, ..base }
        }
        Preset::ColourCycle => Key { hue_deg: 360.0 * t, ..base },
    }
}
