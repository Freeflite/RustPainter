// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! Per-call picker state, kept in a thread-local while the window is up.

use std::cell::RefCell;

use anyhow::{bail, Result};
use image::RgbImage;
use windows_sys::Win32::Foundation::RECT;
use windows_sys::Win32::UI::HiDpi::GetDpiForSystem;

use crate::bitmap::Surface;
use crate::draw::Fonts;
use crate::state::{Event, Picker, Reply};
use crate::{Marker, Outcome, Rect, Step};

mod paint;

/// Outline thickness of boxes confirmed in earlier steps, and of the box being drawn.
const DONE_T: i32 = 3;
const CURRENT_T: i32 = 2;

thread_local! {
    static CURRENT: RefCell<Option<Session>> = const { RefCell::new(None) };
}

/// Clears this thread's session (freeing its GDI objects) when dropped.
pub struct Installed(());

impl Drop for Installed {
    fn drop(&mut self) {
        drop(CURRENT.with(|c| c.try_borrow_mut().ok().and_then(|mut s| s.take())));
    }
}

/// Makes `s` this thread's session. Fails if a picker is already running on this thread.
pub fn install(s: Session) -> Result<Installed> {
    CURRENT.with(|c| match c.try_borrow_mut() {
        Ok(mut slot) if slot.is_none() => {
            *slot = Some(s);
            Ok(Installed(()))
        }
        _ => bail!("pick_regions is already running on this thread"),
    })
}

/// Runs `f` on the session; `None` if there is none or it is in use (a re-entrant message).
pub fn with<R>(f: impl FnOnce(&mut Session) -> R) -> Option<R> {
    CURRENT.with(|c| c.try_borrow_mut().ok()?.as_mut().map(f))
}

/// Which part of the window needs repainting after an event.
pub enum Damage {
    None,
    Full,
    Area(RECT),
}

/// Everything one `pick_regions` call needs between window messages.
pub struct Session {
    picker: Picker,
    steps: Vec<(String, String)>,
    /// Markers for the current review screen; `None` until the caller has supplied them.
    markers: Option<Vec<Marker>>,
    outcome: Option<Outcome>,
    shot: Surface,
    back: Surface,
    shade: Surface,
    fonts: Fonts,
    scale: f32,
}

impl Session {
    pub fn new(shot: &RgbImage, steps: &[Step]) -> Result<Session> {
        let shot = Surface::from_rgb(shot)?;
        // SAFETY: plain query with no arguments.
        let scale = (unsafe { GetDpiForSystem() } as f32 / 96.0).clamp(1.0, 4.0);
        Ok(Session {
            picker: Picker::new(steps.len()),
            steps: steps.iter().map(|s| (s.title.to_owned(), s.hint.to_owned())).collect(),
            markers: None,
            outcome: None,
            back: Surface::new(shot.w, shot.h)?,
            shade: Surface::solid(12, 12, 16)?,
            shot,
            fonts: Fonts::new(scale)?,
            scale,
        })
    }

    /// Applies an event and reports what to repaint.
    pub fn handle(&mut self, event: Event) -> Damage {
        let event = self.clamp(event);
        let before = self.picker.current();
        let reply = self.picker.handle(event);
        if !self.picker.in_review() {
            self.markers = None;
        }
        match reply {
            Reply::Nothing => Damage::None,
            Reply::Done(outcome) => {
                self.outcome = Some(outcome);
                Damage::None
            }
            // A drag only moves the current box: repaint where it was and where it is.
            Reply::Redraw if matches!(event, Event::Move(..)) => {
                let spots = [before, self.picker.current()];
                let pad = DONE_T.max(CURRENT_T) + 1;
                spots
                    .into_iter()
                    .flatten()
                    .map(|r| inflate(r, pad))
                    .reduce(union)
                    .map_or(Damage::None, Damage::Area)
            }
            Reply::Redraw => Damage::Full,
        }
    }

    pub fn finished(&self) -> bool {
        self.outcome.is_some()
    }

    pub fn take_outcome(&mut self) -> Option<Outcome> {
        self.outcome.take()
    }

    /// The final boxes, if the review screen is up and still needs its markers.
    pub fn wants_markers(&self) -> Option<Vec<Rect>> {
        self.markers.is_none().then(|| self.picker.final_boxes()).flatten()
    }

    pub fn set_markers(&mut self, markers: Vec<Marker>) {
        self.markers = Some(markers);
    }

    /// Keeps mouse positions on the screenshot (captured drags can leave the window).
    fn clamp(&self, event: Event) -> Event {
        let x = |x: i32| x.clamp(0, self.shot.w - 1);
        let y = |y: i32| y.clamp(0, self.shot.h - 1);
        match event {
            Event::Down(a, b) => Event::Down(x(a), y(b)),
            Event::Move(a, b) => Event::Move(x(a), y(b)),
            Event::Up(a, b) => Event::Up(x(a), y(b)),
            Event::DoubleClick(a, b) => Event::DoubleClick(x(a), y(b)),
            key => key,
        }
    }
}

fn inflate(r: Rect, pad: i32) -> RECT {
    RECT { left: r.x - pad, top: r.y - pad, right: r.x + r.w + pad, bottom: r.y + r.h + pad }
}

fn union(a: RECT, b: RECT) -> RECT {
    RECT {
        left: a.left.min(b.left),
        top: a.top.min(b.top),
        right: a.right.max(b.right),
        bottom: a.bottom.max(b.bottom),
    }
}
