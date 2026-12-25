// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! Stroke ordering.

use crate::geom::Pt;
use crate::next_end::next_end;

/// Orders strokes nearest-neighbor style (reversing them when that's shorter) so the
/// mouse doesn't jump back and forth across the canvas. `links(a, b)`: whether a drag
/// ending at `a` would carry on to a stroke starting at `b`.
pub(super) fn order_strokes(mut strokes: Vec<Vec<Pt>>, pen: &mut Pt, links: impl Fn(Pt, Pt) -> bool) -> Vec<Vec<Pt>> {
    let mut out = Vec::with_capacity(strokes.len());
    let mut used = vec![false; strokes.len()];
    for _ in 0..strokes.len() {
        let (pick, flip, _) = next_end(*pen, &strokes, &used, &links);
        used[pick] = true;
        let mut s = std::mem::take(&mut strokes[pick]);
        if flip {
            s.reverse();
        }
        *pen = *s.last().unwrap();
        out.push(s);
    }
    out
}
