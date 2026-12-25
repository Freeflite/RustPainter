// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! Deep calibration: sheets of test marks covering every brush type, size, opacity,
//! number of passes and colour mix, each sheet screenshotted with a record of every
//! mark. This only captures; what the marks show is worked out afterwards (as often as
//! needed, without painting again), to learn how each move really looks and what it
//! costs: the actions library the planner picks its moves from. Colours stay the typed
//! hex values; marks are read against the known marks on the same sheet.
//!
//! - `spec`: what a test is (brush, size, opacity, spacing, colour, shape, cell).
//! - `families`: the tests: spots, opacity and passes, blends, textured strokes, and
//!   random checks.
//! - `grid`: cells on the canvas, the strokes for each shape, packing into sheets.
//! - `capture`: paints one sheet in the game and screenshots it.
//! - `store`: the folder of sheets, and resuming where a run stopped.
//! - `preview`: a drawing of each sheet for a dry run.
//! - `analyze`: what the painted sheets show, worked out from their screenshots.

pub mod analyze;
pub mod capture;
pub mod families;
mod grid;
pub mod preview;
pub mod spec;
pub mod store;
