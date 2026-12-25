// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! Neon signs, the game side: what setup learns about a neon sign, building the frames
//! to paint (pictures, presets, text), planning them, and driving the neon editor.
//!
//! The planning itself is portable and lives in `rustpainter_core::neon` (and the
//! animation presets in `rustpainter_core::anim`).

pub mod check;
pub mod controls;
pub mod frames;
pub mod job;
pub mod measure;
pub mod paint;
pub mod planning;
pub mod sign;
pub mod text_fit;
