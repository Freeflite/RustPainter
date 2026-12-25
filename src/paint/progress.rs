// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! One-line progress display. Progress and time left are weighted by each stroke's
//! estimated time, so one long background stroke doesn't skew the estimate.

use crate::game::guard;
use crate::out::{self, Event, ProgressInfo};
use std::time::Instant;

pub struct Progress {
    /// Estimated seconds for the whole plan and for the part already painted.
    total_est: f64,
    done_est: f64,
    /// Estimated seconds of the part painted in this run (for the speed ratio).
    run_est: f64,
    strokes_total: usize,
    strokes_done: usize,
    started: Instant,
    last_print: Option<Instant>,
}

impl Progress {
    pub fn new(total_est: f64, done_est: f64, strokes_total: usize, strokes_done: usize) -> Self {
        Self { total_est, done_est, run_est: 0.0, strokes_total, strokes_done, started: Instant::now(), last_print: None }
    }

    /// Records a finished stroke of `step`.
    pub fn stroke_done(&mut self, step: usize, steps: usize, est_secs: f64) {
        self.done_est += est_secs;
        self.run_est += est_secs;
        self.strokes_done += 1;
        if self.last_print.is_some_and(|t| t.elapsed().as_millis() < 500) {
            return;
        }
        self.last_print = Some(Instant::now());
        let elapsed = self.elapsed();
        // Real seconds per estimated second so far in this run.
        let pace = if self.run_est > 0.0 { elapsed / self.run_est } else { 1.0 };
        let info = ProgressInfo {
            fraction: self.done_est / self.total_est.max(1e-9),
            step,
            steps,
            strokes_done: self.strokes_done,
            strokes_total: self.strokes_total,
            elapsed,
            left: (self.total_est - self.done_est).max(0.0) * pace,
        };
        guard::progress(info);
        out::emit(Event::Progress(info));
    }

    pub fn elapsed(&self) -> f64 {
        self.started.elapsed().as_secs_f64()
    }
}
