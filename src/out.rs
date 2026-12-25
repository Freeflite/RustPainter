// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! Where the game flows (setup, calibrate, paint) report to: the terminal by default, or
//! the window when it has installed a sink. Also carries the window's Stop request.

use std::io::Write;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};

/// Painting progress, weighted by estimated stroke time.
#[derive(Debug, Clone, Copy, Default)]
pub struct ProgressInfo {
    pub fraction: f64,
    /// Step being painted.
    pub step: usize,
    pub steps: usize,
    pub strokes_done: usize,
    pub strokes_total: usize,
    pub elapsed: f64,
    pub left: f64,
}

#[derive(Debug, Clone)]
pub enum Event {
    /// A line of status text.
    Line(String),
    Progress(ProgressInfo),
    /// Waiting for the user to click back into Rust and press F9.
    Paused(String),
    Resumed,
}

type Sink = Box<dyn Fn(Event) + Send>;

fn sink() -> &'static Mutex<Option<Sink>> {
    static SINK: OnceLock<Mutex<Option<Sink>>> = OnceLock::new();
    SINK.get_or_init(|| Mutex::new(None))
}

/// Sends every later event to `f` instead of the terminal.
pub fn set_sink(f: impl Fn(Event) + Send + 'static) {
    *sink().lock().unwrap() = Some(Box::new(f));
}

pub fn emit(e: Event) {
    if let Some(f) = sink().lock().unwrap().as_ref() {
        return f(e);
    }
    match e {
        Event::Line(l) => println!("{l}"),
        Event::Progress(p) => {
            print!(
                "\r  {:5.1}%  step {}/{}  stroke {}/{}  elapsed {}  left ~{}      ",
                100.0 * p.fraction,
                p.step + 1,
                p.steps,
                p.strokes_done,
                p.strokes_total,
                crate::report::fmt_dur(p.elapsed),
                crate::report::fmt_dur(p.left)
            );
            let _ = std::io::stdout().flush();
        }
        Event::Paused(msg) => println!("\n{msg}"),
        Event::Resumed => println!("Resuming: redoing the current stroke."),
    }
}

/// `println!`, but through the current sink.
macro_rules! say {
    () => { $crate::out::emit($crate::out::Event::Line(String::new())) };
    ($($t:tt)*) => { $crate::out::emit($crate::out::Event::Line(format!($($t)*))) };
}
pub(crate) use say;

static STOP: AtomicBool = AtomicBool::new(false);

/// Asks the running flow to stop (from the window's Stop or Cancel button).
pub fn request_stop() {
    STOP.store(true, Ordering::SeqCst);
}

/// Clears a stop request before a new flow starts.
pub fn clear_stop() {
    STOP.store(false, Ordering::SeqCst);
}

pub fn stop_requested() -> bool {
    STOP.load(Ordering::SeqCst)
}
