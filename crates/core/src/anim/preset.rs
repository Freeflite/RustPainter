// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! The animation presets offered for animated neon signs, their names and roughly how
//! long each takes to paint compared with a single picture.

use serde::{Deserialize, Serialize};

/// A ready-made way of turning one picture (or text) into the frames of an animated sign.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Preset {
    Still,
    Flicker,
    DrawOn,
    Typewriter,
    WordByWord,
    Pulse,
    GrowIn,
    Flip,
    Spin,
    Wobble,
    ScrollLeft,
    ScrollRight,
    ScrollUp,
    ScrollDown,
    ScrollDiagonal,
    Bounce,
    Shake,
    ColourCycle,
}

impl Preset {
    /// Every preset, in the order a menu should list them.
    pub const ALL: [Preset; 18] = [
        Preset::Still,
        Preset::Flicker,
        Preset::DrawOn,
        Preset::Typewriter,
        Preset::WordByWord,
        Preset::Pulse,
        Preset::GrowIn,
        Preset::Flip,
        Preset::Spin,
        Preset::Wobble,
        Preset::ScrollLeft,
        Preset::ScrollRight,
        Preset::ScrollUp,
        Preset::ScrollDown,
        Preset::ScrollDiagonal,
        Preset::Bounce,
        Preset::Shake,
        Preset::ColourCycle,
    ];

    /// The name shown to the user, in sentence case.
    pub fn name(self) -> &'static str {
        match self {
            Preset::Still => "Still",
            Preset::Flicker => "Flicker",
            Preset::DrawOn => "Draw on",
            Preset::Typewriter => "Typewriter",
            Preset::WordByWord => "Word by word",
            Preset::Pulse => "Pulse",
            Preset::GrowIn => "Grow in",
            Preset::Flip => "Flip",
            Preset::Spin => "Spin",
            Preset::Wobble => "Wobble",
            Preset::ScrollLeft => "Scroll left",
            Preset::ScrollRight => "Scroll right",
            Preset::ScrollUp => "Scroll up",
            Preset::ScrollDown => "Scroll down",
            Preset::ScrollDiagonal => "Scroll diagonal",
            Preset::Bounce => "Bounce",
            Preset::Shake => "Shake",
            Preset::ColourCycle => "Colour cycle",
        }
    }

    /// True for presets that only make sense for text (they need letters or words).
    pub fn text_only(self) -> bool {
        matches!(self, Preset::Typewriter | Preset::WordByWord)
    }

    /// Rough paint time in units of one full picture.
    ///
    /// About 1 for presets that only add or remove parts (later frames are cheap copies
    /// of earlier ones): still, flicker, draw on, typewriter, and word by word (one word
    /// per frame, which is about the whole text once when it has about `n` words).
    /// About `n` for presets that move or recolour everything, since every frame is a
    /// fresh paint. Grow in is cheaper than that because its early frames are small.
    pub fn relative_cost(self, n: usize) -> f32 {
        let n = n.max(1) as f32;
        match self {
            Preset::Still | Preset::Flicker | Preset::DrawOn | Preset::Typewriter | Preset::WordByWord => 1.0,
            Preset::GrowIn => (n + 1.0) / 2.0,
            _ => n,
        }
    }
}
