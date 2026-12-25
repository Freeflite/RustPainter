// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! RustPainter core: plans fast brush strokes for painting images onto signs in the game Rust.
//!
//! Pipeline: fit the image to the canvas -> reduce it to a few colors -> plan strokes
//! back to front and big brush to small -> simulate the result -> estimate paint time.
//! Portable: no Windows or game-interaction code lives here.

pub mod anim;
pub mod blend;
pub mod brushes;
pub mod color;
pub mod edt;
pub mod estimate;
pub mod geom;
pub mod glow;
pub mod neon;
mod next_end;
pub mod planner;
pub mod profile;
pub mod quantize;
pub mod seen;
pub mod sim;
pub mod tone;
