// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! What a run shows and enforces while it drives the game: the status panel over the game
//! and, if chosen, the input lock that lets only F9 through. The driver keeps both up to
//! date before every action, unlocks while paused, and drops both when it's done.

use super::rect::ScreenRect;
use super::setup_file::Setup;
use crate::out::ProgressInfo;
use crate::report::fmt_dur;
use rustpainter_winio::input_lock::{self, Lock};
use rustpainter_winio::overlay::{self, Look, Overlay};
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::Instant;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Options {
    /// Only F9 (and RustPainter itself) can use the mouse and keyboard while it works.
    pub lock_input: bool,
    /// Show the status panel over the game while it works.
    pub overlay: bool,
}

impl Default for Options {
    fn default() -> Self {
        Options { lock_input: true, overlay: true }
    }
}

static LOCK_INPUT: AtomicBool = AtomicBool::new(true);
static OVERLAY: AtomicBool = AtomicBool::new(true);
static PROGRESS: Mutex<Option<ProgressInfo>> = Mutex::new(None);

/// Sets the options for runs from now on (a running one picks them up at once).
pub fn configure(o: Options) {
    LOCK_INPUT.store(o.lock_input, Ordering::Relaxed);
    OVERLAY.store(o.overlay, Ordering::Relaxed);
}

pub fn options() -> Options {
    Options { lock_input: LOCK_INPUT.load(Ordering::Relaxed), overlay: OVERLAY.load(Ordering::Relaxed) }
}

/// How to stop a run, for the instructions said before it starts.
pub fn stop_hint() -> &'static str {
    if options().lock_input {
        "Stop any time with F9. While it works, the mouse and keyboard are locked (only F9 gets through), so a bump can't spoil it."
    } else {
        "Stop any time by moving the mouse or pressing F9."
    }
}

/// The painting's progress, for the panel.
pub fn progress(p: ProgressInfo) {
    *PROGRESS.lock().unwrap() = Some(p);
}

const LOCKED: [u8; 3] = [232, 163, 61];
const UNLOCKED: [u8; 3] = [70, 140, 220];
const PAUSED: [u8; 3] = [220, 80, 60];
/// The panel's text changes at most this often.
const REFRESH_MS: u128 = 500;
/// Gap from the screen's edge, and kept clear around the canvas (its frame is read too)
/// and the controls.
const MARGIN: i32 = 16;
const CLEARANCE: i32 = 40;
/// Top of the panel at top centre: low enough to leave the bar that remote-desktop tools
/// put there ("Remote session in progress") showing.
const TOP_MID: i32 = 56;

/// Where the panel goes: top centre, else bottom centre, else a corner, whichever first
/// keeps clear of everything in `avoid`.
pub fn spot(screen: (u32, u32), size: (u32, u32), avoid: &[ScreenRect]) -> (i32, i32) {
    let (sw, sh, w, h) = (screen.0 as i32, screen.1 as i32, size.0 as i32, size.1 as i32);
    let (mid, right, bottom) = ((sw - w) / 2, sw - w - MARGIN, sh - h - MARGIN);
    let places = [(mid, TOP_MID), (mid, bottom), (MARGIN, MARGIN), (right, MARGIN), (MARGIN, bottom), (right, bottom)];
    let clear = |&(x, y): &(i32, i32)| {
        avoid.iter().all(|r| {
            x + w <= r.x - CLEARANCE || x >= r.x + r.w + CLEARANCE || y + h <= r.y - CLEARANCE || y >= r.y + r.h + CLEARANCE
        })
    };
    places.iter().copied().find(clear).unwrap_or(places[0])
}

pub struct Guard {
    what: String,
    spot: (i32, i32),
    started: Instant,
    lock: Option<Lock>,
    panel: Option<Overlay>,
    /// Windows refused the hooks or the window once: don't keep trying.
    lock_failed: bool,
    panel_failed: bool,
    refreshed: Option<Instant>,
}

impl Guard {
    /// For a run on `setup`'s sign; `what` finishes "RustPainter is ...".
    pub fn new(what: &str, setup: &Setup) -> Guard {
        *PROGRESS.lock().unwrap() = None;
        let spot = spot((setup.screen_w, setup.screen_h), overlay::size(), &[setup.canvas, setup.controls]);
        Guard { what: what.into(), spot, started: Instant::now(), lock: None, panel: None, lock_failed: false, panel_failed: false, refreshed: None }
    }

    /// Changes what the panel says it's doing.
    pub fn doing(&mut self, what: &str) {
        self.what = what.into();
        self.refreshed = None;
    }

    /// Before every action: locks (if chosen) and keeps the panel up to date.
    pub fn driving(&mut self) {
        input_lock::beat();
        let o = options();
        if o.lock_input && self.lock.is_none() && !self.lock_failed {
            self.lock = input_lock::engage();
            self.lock_failed = self.lock.is_none();
            self.refreshed = None;
        } else if !o.lock_input && self.lock.is_some() {
            self.lock = None;
            self.refreshed = None;
        }
        if self.refreshed.is_some_and(|t| t.elapsed().as_millis() < REFRESH_MS) {
            return;
        }
        self.refreshed = Some(Instant::now());
        let look = self.working();
        self.show(look);
    }

    /// Another window took the focus: unlock, so the user can click back into Rust.
    pub fn paused(&mut self, thief: &str) {
        self.lock = None;
        self.refreshed = None;
        self.show(Look {
            title: "RustPainter paused".into(),
            lines: vec![format!("{thief} took the focus."), "Click back into Rust (not on the canvas), then press F9 to carry on.".into()],
            accent: PAUSED,
        });
    }

    fn working(&self) -> Look {
        let locked = self.lock.is_some();
        let done = match *PROGRESS.lock().unwrap() {
            Some(p) => format!(
                "Step {} of {}  ·  {:.0}% done  ·  about {} left",
                (p.step + 1).min(p.steps),
                p.steps,
                100.0 * p.fraction,
                fmt_dur(p.left)
            ),
            None => format!("{} so far", fmt_dur(self.started.elapsed().as_secs_f64())),
        };
        let stop = if locked { "Mouse and keyboard are locked  ·  F9 stops" } else { "F9 or moving the mouse stops it" };
        Look { title: format!("RustPainter is {}", self.what), lines: vec![done, stop.into()], accent: if locked { LOCKED } else { UNLOCKED } }
    }

    fn show(&mut self, look: Look) {
        if !options().overlay {
            self.panel = None;
            return;
        }
        match &self.panel {
            Some(p) => p.set(look),
            None if !self.panel_failed => {
                self.panel = Overlay::open(self.spot.0, self.spot.1, look);
                self.panel_failed = self.panel.is_none();
            }
            None => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: (u32, u32) = (2560, 1440);
    const PANEL: (u32, u32) = (700, 116);

    fn r(x: i32, y: i32, w: i32, h: i32) -> ScreenRect {
        ScreenRect { x, y, w, h }
    }

    #[test]
    fn the_panel_sits_top_centre_when_that_is_clear() {
        // The picture frame and the sign editor's controls on a 2560 x 1440 screen.
        assert_eq!(spot(SCREEN, PANEL, &[r(682, 447, 623, 451), r(2005, 151, 533, 929)]), (930, 56));
    }

    #[test]
    fn the_panel_moves_off_a_tall_canvas() {
        // A canvas reaching the top: bottom centre, unless that's taken too.
        assert_eq!(spot(SCREEN, PANEL, &[r(900, 40, 800, 1100), r(2005, 151, 533, 929)]), (930, 1308));
        let big = r(760, 40, 1100, 1380);
        assert_eq!(spot(SCREEN, PANEL, &[big, r(2005, 151, 533, 929)]), (16, 16));
    }

    #[test]
    fn options_default_to_locked_with_the_panel() {
        let o: Options = serde_json::from_str("{}").unwrap();
        assert_eq!(o, Options { lock_input: true, overlay: true });
    }
}
