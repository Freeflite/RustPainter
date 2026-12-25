// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

use super::{Event::*, Key, Picker, Reply};
use crate::{Outcome, Rect};

fn drag(p: &mut Picker, a: (i32, i32), b: (i32, i32)) -> Reply {
    p.handle(Down(a.0, a.1));
    p.handle(Move(b.0, b.1));
    p.handle(Up(b.0, b.1))
}

/// What Windows sends for a double-click with CS_DBLCLKS.
fn double_click(p: &mut Picker, x: i32, y: i32) {
    for e in [Down(x, y), Up(x, y), DoubleClick(x, y), Up(x, y)] {
        p.handle(e);
    }
}

#[test]
fn tiny_drag_is_ignored() {
    let mut p = Picker::new(2);
    drag(&mut p, (10, 10), (16, 100)); // 7 px wide
    drag(&mut p, (10, 10), (100, 16)); // 7 px tall
    assert_eq!(p.current(), None);
    drag(&mut p, (10, 10), (100, 100));
    assert_eq!(drag(&mut p, (50, 50), (53, 53)), Reply::Nothing);
    assert_eq!(p.current(), Some(Rect::from_corners((10, 10), (100, 100))));
    drag(&mut p, (50, 50), (57, 57)); // exactly 8×8 counts
    assert_eq!(p.current(), Some(Rect { x: 50, y: 50, w: 8, h: 8 }));
}

#[test]
fn drag_creates_box_and_previews_while_dragging() {
    let mut p = Picker::new(2);
    p.handle(Down(100, 80));
    assert_eq!(p.handle(Move(20, 30)), Reply::Redraw);
    assert_eq!(p.current(), Some(Rect::from_corners((100, 80), (20, 30))));
    p.handle(Up(20, 30));
    assert_eq!(p.current(), Some(Rect { x: 20, y: 30, w: 81, h: 51 }));
    assert_eq!(p.step(), 0);
}

#[test]
fn second_drag_replaces_box() {
    let mut p = Picker::new(2);
    drag(&mut p, (10, 10), (100, 100));
    drag(&mut p, (200, 200), (300, 260));
    assert_eq!(p.current(), Some(Rect::from_corners((200, 200), (300, 260))));
}

#[test]
fn double_click_inside_confirms_and_advances() {
    let mut p = Picker::new(2);
    drag(&mut p, (10, 10), (100, 100));
    assert_eq!(p.handle(DoubleClick(50, 50)), Reply::Redraw);
    assert_eq!(p.step(), 1);
    assert_eq!(p.current(), None);
    let done: Vec<_> = p.confirmed().collect();
    assert_eq!(done, vec![(0, Rect::from_corners((10, 10), (100, 100)))]);
}

#[test]
fn double_click_outside_or_without_box_is_ignored() {
    let mut p = Picker::new(2);
    double_click(&mut p, 50, 50);
    assert_eq!((p.step(), p.current()), (0, None));
    drag(&mut p, (10, 10), (100, 100));
    double_click(&mut p, 101, 50);
    assert_eq!(p.step(), 0);
    assert_eq!(p.current(), Some(Rect::from_corners((10, 10), (100, 100))));
}

#[test]
fn real_double_click_sequence_confirms_without_changing_box() {
    let mut p = Picker::new(2);
    drag(&mut p, (10, 10), (100, 100));
    double_click(&mut p, 40, 60);
    assert_eq!(p.step(), 1);
    assert_eq!(p.confirmed().next(), Some((0, Rect::from_corners((10, 10), (100, 100)))));
}

#[test]
fn backspace_restores_previous_box() {
    let mut p = Picker::new(2);
    drag(&mut p, (10, 10), (100, 100));
    double_click(&mut p, 50, 50);
    drag(&mut p, (200, 200), (300, 300));
    assert_eq!(p.handle(Key(Key::Backspace)), Reply::Redraw);
    assert_eq!(p.step(), 0);
    assert_eq!(p.current(), Some(Rect::from_corners((10, 10), (100, 100))));
    assert_eq!(p.handle(Key(Key::Backspace)), Reply::Nothing);
}

#[test]
fn backspace_in_review_returns_to_last_step() {
    let mut p = confirmed_two();
    p.handle(Key(Key::Backspace));
    assert!(!p.in_review());
    assert_eq!(p.current(), Some(Rect::from_corners((200, 200), (300, 300))));
}

#[test]
fn r_in_review_restarts() {
    let mut p = confirmed_two();
    assert_eq!(p.handle(Key(Key::R)), Reply::Redraw);
    assert_eq!((p.step(), p.current()), (0, None));
    assert_eq!(p.confirmed().count(), 0);
}

#[test]
fn r_and_enter_do_nothing_during_box_steps() {
    let mut p = Picker::new(2);
    drag(&mut p, (10, 10), (100, 100));
    assert_eq!(p.handle(Key(Key::R)), Reply::Nothing);
    assert_eq!(p.handle(Key(Key::Enter)), Reply::Nothing);
    assert!(p.current().is_some());
}

#[test]
fn enter_in_review_returns_boxes_in_order() {
    let mut p = confirmed_two();
    let expected = vec![Rect::from_corners((10, 10), (100, 100)), Rect::from_corners((200, 200), (300, 300))];
    assert_eq!(p.handle(Key(Key::Enter)), Reply::Done(Outcome::Confirmed(expected)));
}

#[test]
fn escape_cancels_anywhere() {
    let mut p = Picker::new(2);
    assert_eq!(p.handle(Key(Key::Escape)), Reply::Done(Outcome::Cancelled));
    let mut p = confirmed_two();
    assert_eq!(p.handle(Key(Key::Escape)), Reply::Done(Outcome::Cancelled));
}

#[test]
fn mouse_is_ignored_in_review() {
    let mut p = confirmed_two();
    assert_eq!(drag(&mut p, (400, 400), (500, 500)), Reply::Nothing);
    assert_eq!(p.final_boxes().map(|b| b.len()), Some(2));
}

fn confirmed_two() -> Picker {
    let mut p = Picker::new(2);
    drag(&mut p, (10, 10), (100, 100));
    double_click(&mut p, 50, 50);
    drag(&mut p, (200, 200), (300, 300));
    double_click(&mut p, 250, 250);
    assert!(p.in_review());
    p
}
