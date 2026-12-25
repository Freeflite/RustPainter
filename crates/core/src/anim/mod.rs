// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! Animations for neon signs: turns one picture (or text) into the frames of an animated
//! sign with presets like scroll, flip, pulse and spin.
//!
//! Animated signs have 3 or 5 frames. A preset gives each frame a [`Key`] (offset, turn,
//! scale, shown or not, colour shift, how much is drawn); [`frames`] letterboxes the
//! picture onto the sign's canvas and draws it once per key. Every preset loops back
//! cleanly to frame 0.

mod canvas;
mod fit;
mod frames;
mod hue;
mod keys;
mod preset;
mod render;
mod resize;
mod reveal;
mod suggest;

pub use frames::{frames, render_keys, text_frames};
pub use keys::{keys, Key};
pub use preset::Preset;
pub use suggest::suggest;

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_text;
