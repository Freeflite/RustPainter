// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! Copying the frame before instead of painting a frame of tubes fresh. Animations that
//! add to a picture (draw on, typewriter) cut lines at a different place each frame, so
//! the tubes never match exactly; what matters is what's already lit. After COPY PREVIOUS
//! FRAME only the tubes with a real part new are painted, and whatever the new frame
//! no longer has is erased (where it's clear of the new tubes; right next to them the glow
//! hides it anyway). Frames that change a lot (scrolls, spins) aren't copied.

use super::tubes::Tubes;
use crate::color::Rgb;
use crate::geom::{self, Pt};

/// What copying needs: the tubes still to paint and the eraser dabs.
pub(super) struct Additions {
    pub tubes: Vec<Tubes>,
    pub erase: Vec<Vec<Pt>>,
}

/// From the previous frame's `prev` to a frame of `cur` tubes, which on a blank frame
/// give `want`. None when too much would have to go.
pub(super) fn additions(prev: &[Option<Rgb>], cur: &[Tubes], want: &[Option<Rgb>], palette: &[Rgb], w: usize, h: usize, radii: &[f32; 4]) -> Option<Additions> {
    let lit = want.iter().filter(|c| c.is_some()).count();
    let extra: Vec<bool> = prev.iter().zip(want).map(|(p, q)| p.is_some() && q.is_none()).collect();
    if extra.iter().filter(|&&e| e).count() > lit / 50 + 20 {
        return None;
    }
    let tubes = cur
        .iter()
        .map(|t| {
            let color = Some(palette[t.color]);
            let r = radii[t.size.min(3)];
            let strokes = t
                .strokes
                .iter()
                .filter(|s| {
                    // Each frame traces a little differently, so a line already there
                    // differs by a cell or two: only a line with a real part new counts
                    // (the check after the frame fills any small gap left).
                    // Only the cells this line ends up owning count: where colours overlap,
                    // another line paints over part of it.
                    let (mut new, mut all) = (0usize, 0usize);
                    geom::stroke(w, h, s, r, |i| {
                        if want[i] == color {
                            all += 1;
                            new += usize::from(prev[i] != color);
                        }
                    });
                    new * 4 > all && new >= 3
                })
                .cloned()
                .collect();
            Tubes { strokes, ..t.clone() }
        })
        .filter(|t| !t.strokes.is_empty())
        .collect();
    let r0 = radii[0];
    let near = grow(&want.iter().map(Option::is_some).collect::<Vec<_>>(), w, h, r0.ceil() as i32 + 1);
    let clear: Vec<bool> = extra.iter().zip(&near).map(|(&e, &n)| e && !n).collect();
    Some(Additions { tubes, erase: spread(&clear, w, r0) })
}

/// `cells` grown by `by` cells (chessboard).
fn grow(cells: &[bool], w: usize, h: usize, by: i32) -> Vec<bool> {
    let mut out = vec![false; cells.len()];
    for (i, _) in cells.iter().enumerate().filter(|(_, &c)| c) {
        let (x, y) = ((i % w) as i32, (i / w) as i32);
        for ny in (y - by).max(0)..=(y + by).min(h as i32 - 1) {
            for nx in (x - by).max(0)..=(x + by).min(w as i32 - 1) {
                out[ny as usize * w + nx as usize] = true;
            }
        }
    }
    out
}

/// Dab centres covering `marked`, each covering its neighbours within `r`.
fn spread(marked: &[bool], w: usize, r: f32) -> Vec<Vec<Pt>> {
    let mut left = marked.to_vec();
    let mut dabs = Vec::new();
    let reach = r.floor() as i64;
    let h = (marked.len() / w.max(1)) as i64;
    for i in 0..left.len() {
        if !left[i] {
            continue;
        }
        let (x, y) = ((i % w) as i64, (i / w) as i64);
        dabs.push(vec![[x as f32, y as f32]]);
        for ny in (y - reach).max(0)..=(y + reach).min(h - 1) {
            for nx in (x - reach).max(0)..=(x + reach).min(w as i64 - 1) {
                if ((nx - x).pow(2) + (ny - y).pow(2)) as f32 <= r * r {
                    left[ny as usize * w + nx as usize] = false;
                }
            }
        }
    }
    dabs
}

#[cfg(test)]
mod tests {
    use super::*;

    const R: [f32; 4] = [2.0, 2.7, 3.9, 5.8];

    fn bar(x0: f32, x1: f32) -> Tubes {
        Tubes { color: 0, size: 0, strokes: vec![vec![[x0, 10.0], [x1, 10.0]]] }
    }

    fn lit(t: &[Tubes], w: usize, h: usize) -> Vec<Option<Rgb>> {
        let mut out = vec![None; w * h];
        for s in t.iter().flat_map(|t| &t.strokes) {
            geom::stroke(w, h, s, R[0], |i| out[i] = Some([0, 255, 0]));
        }
        out
    }

    #[test]
    fn a_line_drawn_further_paints_only_the_new_part_once() {
        let (w, h) = (60, 20);
        let prev = lit(&[bar(5.0, 25.0)], w, h);
        // Next frame: the same line traced longer, plus an unchanged one isn't repainted.
        let cur = vec![bar(5.0, 40.0)];
        let want = lit(&cur, w, h);
        let a = additions(&prev, &cur, &want, &[[0, 255, 0]], w, h, &R).expect("copyable");
        assert_eq!(a.tubes.len(), 1);
        assert!(a.erase.is_empty());
        let same = additions(&prev, &[bar(5.0, 25.0)], &prev, &[[0, 255, 0]], w, h, &R).unwrap();
        assert!(same.tubes.is_empty(), "nothing new");
    }

    #[test]
    fn a_moved_line_is_not_copied() {
        let (w, h) = (60, 20);
        let prev = lit(&[bar(5.0, 55.0)], w, h);
        let cur = vec![Tubes { color: 0, size: 0, strokes: vec![vec![[5.0, 3.0], [55.0, 3.0]]] }];
        let want = lit(&cur, w, h);
        assert!(additions(&prev, &cur, &want, &[[0, 255, 0]], w, h, &R).is_none());
    }
}
