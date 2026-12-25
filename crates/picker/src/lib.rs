// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! Fullscreen region picker: drag boxes on a screenshot, double-click to confirm.
//!
//! [`pick_regions`] shows a screenshot of the primary monitor fullscreen, lets the user
//! drag one box per [`Step`], then shows a review screen with caller-supplied [`Marker`]s.

mod bitmap;
mod draw;
mod session;
mod state;
mod window;

/// A box on the screen, in physical pixels. `w` and `h` count pixels, so they are ≥ 1.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Rect {
    /// The box spanned by two corner pixels in any order, inclusive of both corners.
    pub fn from_corners(a: (i32, i32), b: (i32, i32)) -> Rect {
        Rect { x: a.0.min(b.0), y: a.1.min(b.1), w: (a.0 - b.0).abs() + 1, h: (a.1 - b.1).abs() + 1 }
    }

    /// Whether pixel `(x, y)` lies inside the box.
    pub fn contains(&self, x: i32, y: i32) -> bool {
        x >= self.x && y >= self.y && x < self.x + self.w && y < self.y + self.h
    }
}

/// A point shown on the review screen, e.g. where the painter will click.
#[derive(Debug, Clone)]
pub struct Marker {
    pub x: i32,
    pub y: i32,
    pub label: String,
}

/// One box-drawing step: a large title and a smaller hint shown in the banner.
#[derive(Debug, Clone, Copy)]
pub struct Step<'a> {
    pub title: &'a str,
    pub hint: &'a str,
}

/// How the picker ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// One box per step, in step order.
    Confirmed(Vec<Rect>),
    Cancelled,
}

/// Shows `shot` fullscreen on the primary monitor and runs one box-drawing step per entry in `steps`,
/// then a review screen with the markers returned by `review(&boxes)`. Blocks until done.
pub fn pick_regions(
    shot: &image::RgbImage,
    steps: &[Step],
    review: &dyn Fn(&[Rect]) -> Vec<Marker>,
) -> anyhow::Result<Outcome> {
    window::run(shot, steps, review)
}

#[cfg(test)]
mod tests {
    use super::Rect;

    #[test]
    fn from_corners_normalizes_and_is_inclusive() {
        let r = Rect { x: 10, y: 20, w: 31, h: 11 };
        assert_eq!(Rect::from_corners((10, 20), (40, 30)), r);
        assert_eq!(Rect::from_corners((40, 30), (10, 20)), r);
        assert_eq!(Rect::from_corners((40, 20), (10, 30)), r);
        assert_eq!(Rect::from_corners((5, 5), (5, 5)), Rect { x: 5, y: 5, w: 1, h: 1 });
    }

    #[test]
    fn contains_covers_both_corners_only() {
        let r = Rect::from_corners((10, 20), (40, 30));
        assert!(r.contains(10, 20) && r.contains(40, 30) && r.contains(25, 25));
        assert!(!r.contains(9, 25) && !r.contains(41, 25));
        assert!(!r.contains(25, 19) && !r.contains(25, 31));
    }
}
