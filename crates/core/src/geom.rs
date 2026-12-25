// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! Brush geometry shared by the planner, simulator and estimator.
//!
//! A hard round brush of radius `r` dragged from `a` to `b` covers every pixel whose
//! center lies within `r` of the segment a-b (a "capsule"). A square brush of half-width
//! `r` covers every pixel within `r` of the segment in chessboard distance.

pub type Pt = [f32; 2];

/// Brush tip shape.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Tip {
    #[default]
    Round,
    /// Axis-aligned square, `r` = half its side: crisp pixel-art pixels and rectangles.
    Square,
}

/// Like `capsule`, for either tip shape.
pub fn capsule_tip(w: usize, h: usize, a: Pt, b: Pt, r: f32, tip: Tip, mut f: impl FnMut(usize) -> bool) -> bool {
    if tip == Tip::Round {
        return capsule(w, h, a, b, r, f);
    }
    let x0 = ((a[0].min(b[0]) - r).floor() as i64).max(0);
    let x1 = ((a[0].max(b[0]) + r).ceil() as i64).min(w as i64 - 1);
    let y0 = ((a[1].min(b[1]) - r).floor() as i64).max(0);
    let y1 = ((a[1].max(b[1]) + r).ceil() as i64).min(h as i64 - 1);
    if x0 > x1 || y0 > y1 {
        return true;
    }
    for y in y0..=y1 {
        for x in x0..=x1 {
            if linf_to_segment([x as f32, y as f32], a, b) <= r + EPS && !f(y as usize * w + x as usize) {
                return false;
            }
        }
    }
    true
}

/// Like `stroke`, for either tip shape.
pub fn stroke_tip(w: usize, h: usize, pts: &[Pt], r: f32, tip: Tip, mut f: impl FnMut(usize)) {
    let segs: Vec<(Pt, Pt)> =
        if pts.len() == 1 { vec![(pts[0], pts[0])] } else { pts.windows(2).map(|s| (s[0], s[1])).collect() };
    for (a, b) in segs {
        capsule_tip(w, h, a, b, r, tip, |i| {
            f(i);
            true
        });
    }
}

/// Chessboard (L-infinity) distance from `p` to the segment a-b: the minimum over t of
/// max(|x - x(t)|, |y - y(t)|), found at an end or where a term crosses zero or the two
/// terms meet.
pub fn linf_to_segment(p: Pt, a: Pt, b: Pt) -> f32 {
    let (u, v) = (a[0] - p[0], a[1] - p[1]);
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let g = |t: f32| (u + t * dx).abs().max((v + t * dy).abs());
    let mut best = g(0.0).min(g(1.0));
    let candidates = [(-u, dx), (-v, dy), (v - u, dx - dy), (-(u + v), dx + dy)];
    for (num, den) in candidates {
        if den != 0.0 {
            let t = num / den;
            if t > 0.0 && t < 1.0 {
                best = best.min(g(t));
            }
        }
    }
    best
}

/// Slack added to r^2 so pixels exactly on the brush edge count as covered.
pub const EPS: f32 = 1e-3;

pub fn dist2(a: Pt, b: Pt) -> f32 {
    let (dx, dy) = (a[0] - b[0], a[1] - b[1]);
    dx * dx + dy * dy
}

pub fn polyline_len(pts: &[Pt]) -> f32 {
    pts.windows(2).map(|s| dist2(s[0], s[1]).sqrt()).sum()
}

/// Calls `f` for each canvas pixel inside the capsule a-b of radius `r`.
/// `f` returns false to stop early; the function then returns false.
pub fn capsule(w: usize, h: usize, a: Pt, b: Pt, r: f32, mut f: impl FnMut(usize) -> bool) -> bool {
    let x0 = ((a[0].min(b[0]) - r).floor() as i64).max(0);
    let x1 = ((a[0].max(b[0]) + r).ceil() as i64).min(w as i64 - 1);
    let y0 = ((a[1].min(b[1]) - r).floor() as i64).max(0);
    let y1 = ((a[1].max(b[1]) + r).ceil() as i64).min(h as i64 - 1);
    if x0 > x1 || y0 > y1 {
        return true;
    }
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let len2 = dx * dx + dy * dy;
    let r2 = r * r + EPS;
    for y in y0..=y1 {
        let py = y as f32 - a[1];
        let row = y as usize * w;
        for x in x0..=x1 {
            let px = x as f32 - a[0];
            let t = if len2 > 0.0 { ((px * dx + py * dy) / len2).clamp(0.0, 1.0) } else { 0.0 };
            let (ex, ey) = (px - t * dx, py - t * dy);
            if ex * ex + ey * ey <= r2 && !f(row + x as usize) {
                return false;
            }
        }
    }
    true
}

/// Calls `f` for each pixel covered by a stroke (pixels may repeat across segments).
pub fn stroke(w: usize, h: usize, pts: &[Pt], r: f32, mut f: impl FnMut(usize)) {
    if pts.len() == 1 {
        capsule(w, h, pts[0], pts[0], r, |i| {
            f(i);
            true
        });
        return;
    }
    for s in pts.windows(2) {
        capsule(w, h, s[0], s[1], r, |i| {
            f(i);
            true
        });
    }
}

/// Ramer-Douglas-Peucker polyline simplification.
pub fn simplify(pts: &[Pt], tol: f32) -> Vec<Pt> {
    if pts.len() < 3 || tol <= 0.0 {
        return pts.to_vec();
    }
    let mut keep = vec![false; pts.len()];
    keep[0] = true;
    keep[pts.len() - 1] = true;
    let mut stack = vec![(0usize, pts.len() - 1)];
    let tol2 = tol * tol;
    while let Some((s, e)) = stack.pop() {
        if e <= s + 1 {
            continue;
        }
        let (a, b) = (pts[s], pts[e]);
        let mut worst = (0.0f32, s);
        for (i, &p) in pts.iter().enumerate().take(e).skip(s + 1) {
            let d = seg_dist2(p, a, b);
            if d > worst.0 {
                worst = (d, i);
            }
        }
        if worst.0 > tol2 {
            keep[worst.1] = true;
            stack.push((s, worst.1));
            stack.push((worst.1, e));
        }
    }
    pts.iter().zip(keep).filter(|(_, k)| *k).map(|(p, _)| *p).collect()
}

fn seg_dist2(p: Pt, a: Pt, b: Pt) -> f32 {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let len2 = dx * dx + dy * dy;
    let t = if len2 > 0.0 { (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / len2).clamp(0.0, 1.0) } else { 0.0 };
    dist2(p, [a[0] + t * dx, a[1] + t * dy])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chessboard_distance_to_segments() {
        assert_eq!(linf_to_segment([0.0, 3.0], [-5.0, 0.0], [5.0, 0.0]), 3.0);
        assert_eq!(linf_to_segment([8.0, 1.0], [-5.0, 0.0], [5.0, 0.0]), 3.0);
        assert_eq!(linf_to_segment([2.0, 2.0], [0.0, 0.0], [0.0, 0.0]), 2.0);
        // Diagonal segment: the point (2, 0) is 1 away (at t where x and y differences meet).
        assert_eq!(linf_to_segment([2.0, 0.0], [0.0, 0.0], [4.0, 4.0]), 1.0);
    }

    #[test]
    fn square_row_paints_an_exact_rectangle() {
        let (w, h) = (20, 10);
        let mut hit = vec![false; w * h];
        stroke_tip(w, h, &[[3.0, 4.0], [12.0, 4.0]], 1.0, Tip::Square, |i| hit[i] = true);
        for y in 0..h {
            for x in 0..w {
                let inside = (2..=13).contains(&x) && (3..=5).contains(&y);
                assert_eq!(hit[y * w + x], inside, "at {x},{y}");
            }
        }
    }
}
