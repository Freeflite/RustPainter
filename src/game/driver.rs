// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! Guarded mouse/keyboard driver. Every action first checks the safety stops:
//! F9 (the same key that starts) or Esc pressed, the mouse moved by hand, or Rust no
//! longer the active window. A run that's `showing` itself also keeps the status panel
//! and the input lock (`guard`) going while it drives.

use super::guard::Guard;
use super::setup_file::Setup;
use crate::out::{self, Event};
use anyhow::Result;
use rustpainter_winio::{input, input_lock, keys, sys, timing};
use std::fmt;
use std::time::Instant;

pub const RUST_EXE: &str = "RustClient.exe";

/// The user (or the system) stopped the run.
#[derive(Debug)]
pub struct Stopped(pub String);

impl fmt::Display for Stopped {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "stopped: {}", self.0)
    }
}

impl std::error::Error for Stopped {}

fn stop<T>(why: impl Into<String>) -> Result<T> {
    Err(Stopped(why.into()).into())
}

pub struct Driver {
    last: Option<(i32, i32)>,
    down: bool,
    require_rust: bool,
    last_full_check: Option<Instant>,
    /// When another window takes the focus: pause until F9 instead of stopping.
    pause_on_focus_loss: bool,
    /// A pause happened since the last `take_paused`.
    paused: bool,
    /// The status panel and input lock, for runs that show themselves.
    guard: Option<Guard>,
}

/// The mouse-position and foreground checks cost a few ms each, so they run at most
/// this often (F9/Esc are still checked before every action).
const FULL_CHECK_EVERY_MS: u128 = 80;

impl Driver {
    /// `require_rust`: stop as soon as the foreground window isn't Rust.
    pub fn new(require_rust: bool) -> Self {
        Self { last: None, down: false, require_rust, last_full_check: None, pause_on_focus_loss: false, paused: false, guard: None }
    }

    /// Shows the status panel over the game (and locks the input, if chosen) from the
    /// first action until the driver is dropped. `what` finishes "RustPainter is ...".
    pub fn showing(mut self, what: &str, setup: &Setup) -> Self {
        self.guard = Some(Guard::new(what, setup));
        self
    }

    /// Changes what the status panel says it's doing.
    pub fn doing(&mut self, what: &str) {
        if let Some(g) = &mut self.guard {
            g.doing(what);
        }
    }

    /// Pause (until the user presses F9 back in Rust) instead of stopping when another
    /// window takes the focus.
    pub fn pausing(mut self) -> Self {
        self.pause_on_focus_loss = true;
        self
    }

    /// True once after a pause: whatever was being painted or set should be redone.
    pub fn take_paused(&mut self) -> bool {
        std::mem::take(&mut self.paused)
    }

    fn pause_until_back(&mut self, thief: Option<String>) -> Result<()> {
        if self.down {
            self.release();
        }
        let thief = thief.as_deref().unwrap_or("another window");
        if let Some(g) = &mut self.guard {
            g.paused(thief);
        }
        out::emit(Event::Paused(format!(
            "Paused: {thief} took the focus. Click back into Rust (not on the canvas), then press F9 to continue. The Stop button in RustPainter (or Esc) stops."
        )));
        loop {
            if keys::is_down(keys::ESCAPE) || out::stop_requested() {
                return stop("stopped while paused");
            }
            let rust_in_front = sys::foreground_process_name().is_some_and(|n| n.eq_ignore_ascii_case(RUST_EXE));
            if rust_in_front && keys::is_down(keys::F9) {
                while keys::is_down(keys::F9) {
                    timing::sleep_ms(15.0);
                }
                break;
            }
            timing::sleep_ms(30.0);
        }
        out::emit(Event::Resumed);
        // The user moved the mouse to click back into Rust: don't count that as a stop.
        self.last = None;
        self.last_full_check = None;
        self.paused = true;
        if let Some(g) = &mut self.guard {
            g.driving();
        }
        Ok(())
    }

    pub fn check(&mut self) -> Result<()> {
        if keys::is_down(keys::F9) || keys::is_down(keys::ESCAPE) {
            return stop("F9/Esc pressed");
        }
        if out::stop_requested() {
            return stop("stopped from the RustPainter window");
        }
        if let Some(g) = &mut self.guard {
            g.driving();
        }
        if self.last_full_check.is_some_and(|t| t.elapsed().as_millis() < FULL_CHECK_EVERY_MS) {
            return Ok(());
        }
        self.last_full_check = Some(Instant::now());
        if let Some((x, y)) = self.last {
            // The cursor can lag a few ms behind SendInput: re-check before blaming the user.
            let mut moved = true;
            for _ in 0..4 {
                let (cx, cy) = input::cursor_pos();
                if (cx - x).abs() <= 6 && (cy - y).abs() <= 6 {
                    moved = false;
                    break;
                }
                timing::sleep_ms(4.0);
            }
            if moved {
                return stop(
                    "the mouse isn't where RustPainter put it. Either it was moved by hand, or Windows \
                     blocked the input (if Rust runs as administrator, run this terminal as administrator too)",
                );
            }
        }
        if self.require_rust {
            match sys::foreground_process_name() {
                Some(n) if n.eq_ignore_ascii_case(RUST_EXE) => {}
                other if self.pause_on_focus_loss => return self.pause_until_back(other),
                other => return stop(format!("Rust is no longer the active window ({})", other.as_deref().unwrap_or("unknown"))),
            }
        }
        Ok(())
    }

    pub fn move_to(&mut self, p: (i32, i32)) -> Result<()> {
        self.check()?;
        input::mouse_move(p.0, p.1);
        self.last = Some(p);
        Ok(())
    }

    pub fn press(&mut self) -> Result<()> {
        self.check()?;
        input::mouse_down();
        self.down = true;
        Ok(())
    }

    /// Releasing is never blocked by the safety stops.
    pub fn release(&mut self) {
        input::mouse_up();
        self.down = false;
    }

    /// Waits, staying responsive to F9/Esc.
    pub fn wait(&mut self, ms: f32) -> Result<()> {
        let mut left = ms as f64;
        while left > 0.0 {
            let chunk = left.min(10.0);
            timing::sleep_ms(chunk);
            left -= chunk;
            input_lock::beat();
            if keys::is_down(keys::F9) || keys::is_down(keys::ESCAPE) {
                return stop("F9/Esc pressed");
            }
        }
        Ok(())
    }

    pub fn click(&mut self, p: (i32, i32), settle_ms: f32) -> Result<()> {
        self.move_to(p)?;
        self.wait(settle_ms)?;
        self.press()?;
        self.wait(30.0)?;
        self.release();
        self.wait(settle_ms)
    }

    pub fn tap(&mut self, vk: u16, delay_ms: f32) -> Result<()> {
        self.check()?;
        input::key_tap(vk);
        self.wait(delay_ms)
    }

    pub fn type_text(&mut self, text: &str, delay_ms: f32) -> Result<()> {
        for c in text.chars() {
            self.check()?;
            input::type_char(c);
            self.wait(delay_ms)?;
        }
        Ok(())
    }
}

impl Drop for Driver {
    fn drop(&mut self) {
        if self.down {
            input::mouse_up();
        }
    }
}
