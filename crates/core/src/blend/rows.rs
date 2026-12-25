// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! Which parts of each row a glaze should cover: the runs whose summed gain, minus a
//! fixed price per stroke, is largest (exact, by dynamic programming over the row).

use super::shape::Shape;
use crate::geom::Pt;

/// Column-wise prefix sums of a per-pixel map: `[y * w + x]` = sum over rows `< y`.
pub fn column_sums(map: &[f32], w: usize, h: usize, out: &mut Vec<f32>) {
    out.clear();
    out.resize((h + 1) * w, 0.0);
    for y in 0..h {
        for x in 0..w {
            out[(y + 1) * w + x] = out[y * w + x] + map[y * w + x];
        }
    }
}

/// Disjoint runs `[l, r]` (each at least `min_len` long) maximising the sum of `b` over
/// the runs minus `price` per run. Returns that total; pushes the runs onto `runs`.
pub fn best_runs(b: &[f32], min_len: usize, price: f32, runs: Option<&mut Vec<(usize, usize)>>) -> f32 {
    let n = b.len();
    let min_len = min_len.max(1);
    if n < min_len {
        return 0.0;
    }
    // best[x]: best total over the first x columns; from[x]: start of the run ending
    // at column x - 1 in that solution, or usize::MAX if that column is left out.
    let mut best = vec![0.0f32; n + 1];
    let mut from = vec![usize::MAX; n + 1];
    let mut pre = 0.0f32;
    let mut pres = vec![0.0f32; n + 1];
    // max over allowed starts l of best[l] - pre[l].
    let mut open = (f32::MIN, 0usize);
    for x in 1..=n {
        pre += b[x - 1];
        pres[x] = pre;
        if x >= min_len {
            let l = x - min_len;
            let cand = best[l] - pres[l];
            if cand > open.0 {
                open = (cand, l);
            }
        }
        best[x] = best[x - 1];
        let with_run = open.0 + pre - price;
        if x >= min_len && with_run > best[x] {
            best[x] = with_run;
            from[x] = open.1;
        }
    }
    if let Some(runs) = runs {
        let start = runs.len();
        let mut x = n;
        while x > 0 {
            if from[x] == usize::MAX {
                x -= 1;
            } else {
                runs.push((from[x], x - 1));
                x = from[x];
            }
        }
        runs[start..].reverse();
    }
    best[n]
}

/// The row lines of `shape`: centre y and the band of pixel rows it owns, top to bottom.
pub fn row_lines(shape: &Shape, h: usize) -> impl Iterator<Item = (usize, usize, usize)> {
    let (before, after) = shape.band();
    (before..h + before).step_by(shape.spacing).map(move |y| (y.min(h - 1), y - before, (y + after + 1).min(h)))
}

/// Shortest run worth a stroke with this brush.
pub fn min_run(shape: &Shape) -> usize {
    (shape.radius.floor() as usize).max(1)
}

/// The stroke covering run `[l, r]` of the row at `y`: a straight drag with its ends
/// pulled in by the brush overhang, or a dab for short runs. Reversed on request.
pub fn run_stroke(shape: &Shape, y: usize, l: usize, r: usize, reverse: bool) -> Vec<Pt> {
    let inset = shape.inset();
    let (a, b) = (l as f32 + inset, r as f32 - inset);
    let y = y as f32;
    let mut s = if b - a < 1.0 { vec![[((l + r) as f32 / 2.0).round(), y]] } else { vec![[a, y], [b, y]] };
    if reverse {
        s.reverse();
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn runs_pay_for_their_strokes() {
        let b = [1.0, 1.0, -0.5, 1.0, 1.0, -5.0, 0.4, 0.4, -1.0, 3.0];
        let mut runs = Vec::new();
        // Bridging the small dip beats two strokes; 0.8 isn't worth a stroke at 1.
        let v = best_runs(&b, 1, 1.0, Some(&mut runs));
        assert_eq!(runs, vec![(0, 4), (9, 9)]);
        assert!((v - (3.5 - 1.0 + 3.0 - 1.0)).abs() < 1e-6);
        // Cheap strokes: the dip is left out instead.
        runs.clear();
        best_runs(&b, 1, 0.1, Some(&mut runs));
        assert_eq!(runs, vec![(0, 1), (3, 4), (6, 7), (9, 9)]);
        // Minimum length 3: the 3.0 at the end takes its neighbours along.
        runs.clear();
        best_runs(&b, 3, 1.0, Some(&mut runs));
        assert_eq!(runs, vec![(0, 4), (6, 9)]);
        assert_eq!(best_runs(&[-1.0; 4], 1, 0.0, None), 0.0);
    }

    #[test]
    fn column_sums_give_band_sums() {
        let (w, h) = (3, 4);
        let map: Vec<f32> = (0..w * h).map(|i| i as f32).collect();
        let mut cs = Vec::new();
        column_sums(&map, w, h, &mut cs);
        // Rows 1..3 of column 2: 5 + 8.
        assert_eq!(cs[3 * w + 2] - cs[w + 2], 13.0);
    }
}
