// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! Thin, safe Win32 wrappers: DPI setup, screen capture, synthetic input, key polling,
//! timing, the input lock and the status panel shown over the game.
pub mod capture;
pub mod dialog;
pub mod input;
pub mod install;
pub mod input_lock;
pub mod instance;
pub mod keys;
pub mod overlay;
pub mod shortcut;
mod overlay_draw;
pub mod sys;
pub mod text;
pub mod timing;

pub use sys::init;
