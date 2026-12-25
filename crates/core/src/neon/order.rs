// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! Stroke order for drawn strokes: always the nearest stroke end next (reversing a stroke
//! when its far end is nearer), and a stroke that starts within `join` cells of where
//! the last one ended continues that drag instead of lifting the brush.

use crate::geom::{dist2, Pt};
use crate::next_end::next_end;

pub(super) fn order_strokes(mut strokes: Vec<Vec<Pt>>, pen: &mut Pt, join: f32) -> Vec<Vec<Pt>> {
    strokes.retain(|s| !s.is_empty());
    let mut out: Vec<Vec<Pt>> = Vec::with_capacity(strokes.len());
    let mut used = vec![false; strokes.len()];
    for _ in 0..strokes.len() {
        let (pick, flip, best) = next_end(*pen, &strokes, &used, |a, b| dist2(a, b) <= join * join);
        used[pick] = true;
        let mut s = std::mem::take(&mut strokes[pick]);
        if flip {
            s.reverse();
        }
        *pen = s[s.len() - 1];
        match out.last_mut() {
            Some(last) if best <= join * join => {
                let skip = usize::from(last.last() == s.first());
                last.extend_from_slice(&s[skip..]);
            }
            _ => out.push(s),
        }
    }
    out
}
