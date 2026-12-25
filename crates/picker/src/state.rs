// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! Pure interaction state machine: mouse and key events in, boxes and an outcome out.
//!
//! No Win32 here, so every rule can be unit-tested.

use crate::{Outcome, Rect};

/// A drag must cover at least this many pixels in both directions to count as a box.
pub const MIN_DRAG: i32 = 8;

/// Keys the picker reacts to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    Enter,
    Escape,
    Backspace,
    R,
}

/// Input events, in window pixel coordinates.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Event {
    Down(i32, i32),
    Move(i32, i32),
    Up(i32, i32),
    DoubleClick(i32, i32),
    Key(Key),
}

/// What changed after an event.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reply {
    /// Nothing visible changed.
    Nothing,
    /// The picture changed; repaint.
    Redraw,
    /// The picker is finished.
    Done(Outcome),
}

/// Box steps followed by a review screen.
#[derive(Debug, Clone)]
pub struct Picker {
    /// Current step; equal to the number of steps on the review screen.
    step: usize,
    /// One slot per step. Slots after `step` keep their boxes so going back loses nothing.
    boxes: Vec<Option<Rect>>,
    /// Press point and latest point of the drag in progress.
    drag: Option<((i32, i32), (i32, i32))>,
}

impl Picker {
    pub fn new(steps: usize) -> Picker {
        Picker { step: 0, boxes: vec![None; steps], drag: None }
    }

    /// Index of the current step; `steps` on the review screen.
    pub fn step(&self) -> usize {
        self.step
    }

    pub fn in_review(&self) -> bool {
        self.step == self.boxes.len()
    }

    /// Boxes confirmed in earlier steps (all boxes on the review screen), with their step index.
    pub fn confirmed(&self) -> impl Iterator<Item = (usize, Rect)> + '_ {
        let done = &self.boxes[..self.step];
        done.iter().enumerate().filter_map(|(i, b)| b.map(|b| (i, b)))
    }

    /// The box being edited in this step: the drag in progress if it is big enough, else the
    /// step's current box. `None` on the review screen.
    pub fn current(&self) -> Option<Rect> {
        if self.in_review() {
            return None;
        }
        let dragged = self.drag.map(|(a, b)| Rect::from_corners(a, b));
        dragged.filter(big_enough).or(self.boxes[self.step])
    }

    /// All boxes in step order once on the review screen.
    pub fn final_boxes(&self) -> Option<Vec<Rect>> {
        self.in_review().then(|| self.boxes.iter().flatten().copied().collect())
    }

    /// Applies one event.
    pub fn handle(&mut self, event: Event) -> Reply {
        match event {
            Event::Key(key) => self.key(key),
            _ if self.in_review() => Reply::Nothing,
            Event::Down(x, y) => self.press(x, y),
            Event::Move(x, y) => match &mut self.drag {
                Some((_, end)) => {
                    *end = (x, y);
                    Reply::Redraw
                }
                None => Reply::Nothing,
            },
            Event::Up(x, y) => self.release(x, y),
            Event::DoubleClick(x, y) => match self.boxes[self.step] {
                Some(b) if b.contains(x, y) => {
                    self.drag = None;
                    self.step += 1;
                    Reply::Redraw
                }
                // Windows turns a quick second press into a double-click; treat it as a press
                // so an immediate re-drag still works. Its release is a tiny, ignored drag.
                _ => self.press(x, y),
            },
        }
    }

    fn press(&mut self, x: i32, y: i32) -> Reply {
        self.drag = Some(((x, y), (x, y)));
        Reply::Nothing
    }

    fn release(&mut self, x: i32, y: i32) -> Reply {
        let Some((start, end)) = self.drag.take() else {
            return Reply::Nothing;
        };
        let was_shown = big_enough(&Rect::from_corners(start, end));
        let r = Rect::from_corners(start, (x, y));
        if big_enough(&r) {
            self.boxes[self.step] = Some(r);
            Reply::Redraw
        } else if was_shown {
            Reply::Redraw // the preview disappears again
        } else {
            Reply::Nothing // a plain click, e.g. the first half of a double-click
        }
    }

    fn key(&mut self, key: Key) -> Reply {
        match key {
            Key::Escape => Reply::Done(Outcome::Cancelled),
            Key::Backspace if self.step > 0 => {
                self.drag = None;
                self.step -= 1;
                Reply::Redraw
            }
            Key::Enter => match self.final_boxes() {
                Some(boxes) => Reply::Done(Outcome::Confirmed(boxes)),
                None => Reply::Nothing,
            },
            Key::R if self.in_review() => {
                *self = Picker::new(self.boxes.len());
                Reply::Redraw
            }
            _ => Reply::Nothing,
        }
    }
}

fn big_enough(r: &Rect) -> bool {
    r.w >= MIN_DRAG && r.h >= MIN_DRAG
}

#[cfg(test)]
mod tests;
