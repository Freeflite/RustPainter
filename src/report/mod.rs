// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! What `plan` and `paint` show and save: preview images, plan.json, the summary text.

mod outputs;
mod summary;

pub use outputs::{simulate, write_outputs, Fidelity, Simulated};
pub use summary::{summary, SummaryInput};

pub fn fmt_dur(s: f64) -> String {
    let s = s.max(0.0).round() as u64;
    let (h, m, sec) = (s / 3600, (s % 3600) / 60, s % 60);
    if h > 0 {
        format!("{h}h {m:02}m {sec:02}s")
    } else if m > 0 {
        format!("{m}m {sec:02}s")
    } else {
        format!("{sec}s")
    }
}
