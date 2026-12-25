// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! Tidying traced centre lines so tubes look whole. Tracing splits a letter into pieces
//! wherever lines meet and stops each piece a pixel or two short of the junction, which
//! leaves gaps and blobs: a K's arms don't reach its stem.
//! - Little spurs where a corner was thinned are dropped.
//! - Pieces that run straight on through a junction (or round to their own start, like
//!   an O) become one drag; two ends still meeting at a point (the two halves of a K's
//!   "<", a V) become one stroke that bends there.
//! - A loose end near another line is stretched onto it, so the two overlap.
//! - A tiny piece on its own (a dot) becomes a single dab.

use crate::geom::{dist2, polyline_len, Pt};
use std::collections::HashMap;

/// Ends this close (px) count as meeting at a junction.
pub(super) const MEET: f32 = 3.5;
/// Pieces meeting at a junction become one drag when they turn less than this (cosine
/// of the angle between their directions, ~35 degrees).
pub(super) const STRAIGHT: f32 = 0.82;
/// How far back from an end its direction is measured (px).
const LOOK_BACK: f32 = 8.0;

fn len(p: &[Pt]) -> f32 {
    polyline_len(p)
}

/// The point `d` px back along `p` from its last point.
fn back_from_end(p: &[Pt], d: f32) -> Pt {
    let mut left = d;
    for w in p.windows(2).rev() {
        let seg = dist2(w[0], w[1]).sqrt();
        if seg >= left {
            let t = left / seg.max(1e-6);
            return [w[1][0] + (w[0][0] - w[1][0]) * t, w[1][1] + (w[0][1] - w[1][1]) * t];
        }
        left -= seg;
    }
    p[0]
}

/// Unit direction an end points out of its piece (end 0 = start, 1 = last point).
pub(super) fn out_dir(p: &[Pt], end: usize) -> Pt {
    let (tip, inner) = if end == 1 {
        (p[p.len() - 1], back_from_end(p, LOOK_BACK))
    } else {
        let rev: Vec<Pt> = p.iter().rev().copied().collect();
        (p[0], back_from_end(&rev, LOOK_BACK))
    };
    let (dx, dy) = (tip[0] - inner[0], tip[1] - inner[1]);
    let n = (dx * dx + dy * dy).sqrt().max(1e-6);
    [dx / n, dy / n]
}

pub(super) fn end_pt(p: &[Pt], end: usize) -> Pt {
    if end == 1 { p[p.len() - 1] } else { p[0] }
}

/// Every point of every piece, bucketed by position, so finding what's near a point
/// looks at a few buckets instead of every piece (busy pictures trace into thousands).
pub(super) struct Near {
    cell: f32,
    map: HashMap<(i32, i32), Vec<(usize, Pt)>>,
}

impl Near {
    fn new(paths: &[Vec<Pt>], cell: f32) -> Near {
        let mut map: HashMap<(i32, i32), Vec<(usize, Pt)>> = HashMap::new();
        for (i, p) in paths.iter().enumerate() {
            for &q in p {
                map.entry(Self::key(q, cell)).or_default().push((i, q));
            }
        }
        Near { cell, map }
    }

    pub(super) fn key(q: Pt, cell: f32) -> (i32, i32) {
        ((q[0] / cell).floor() as i32, (q[1] / cell).floor() as i32)
    }

    /// Nearest point to `q` within `reach` (at most the bucket size), not on piece `skip`.
    fn nearest(&self, q: Pt, skip: usize, reach: f32) -> Option<Pt> {
        let (kx, ky) = Self::key(q, self.cell);
        (-1..=1)
            .flat_map(|dy| (-1..=1).map(move |dx| (kx + dx, ky + dy)))
            .filter_map(|k| self.map.get(&k))
            .flatten()
            .filter(|(i, _)| *i != skip)
            .map(|&(_, p)| (dist2(p, q), p))
            .filter(|(d, _)| *d <= reach * reach)
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, p)| p)
    }
}

/// Tidies traced pieces (pixel coordinates) for tubes `diam` px wide.
pub(super) fn tidy(paths: Vec<Vec<Pt>>, diam: f32) -> Vec<Vec<Pt>> {
    let paths: Vec<Vec<Pt>> = paths.into_iter().filter(|p| !p.is_empty()).collect();
    let short = 0.6 * diam;
    // Spurs: short pieces hanging off another line by one end only.
    let near = Near::new(&paths, MEET);
    let attached = |i: usize, end: usize| near.nearest(end_pt(&paths[i], end), i, MEET).is_some();
    let keep: Vec<bool> = (0..paths.len()).map(|i| !(len(&paths[i]) < short && attached(i, 0) != attached(i, 1))).collect();
    let paths: Vec<Vec<Pt>> = paths.into_iter().zip(keep).filter(|(_, k)| *k).map(|(p, _)| p).collect();
    let mut paths = super::tube_chain::join(paths);
    // Stretch loose ends onto the line they nearly meet.
    let reach = 1.5 * MEET;
    let near = Near::new(&paths, reach);
    for (i, p) in paths.iter_mut().enumerate() {
        if closed(p) {
            continue;
        }
        for end in [0, 1] {
            let q = end_pt(p, end);
            if let Some(t) = near.nearest(q, i, reach).filter(|t| dist2(*t, q) > 1.0) {
                if end == 1 {
                    p.push(t);
                } else {
                    p.insert(0, t);
                }
            }
        }
    }
    // Lone dots become one dab.
    paths.into_iter().map(|p| if len(&p) < short && p.len() > 1 { vec![p[p.len() / 2]] } else { p }).collect()
}

fn closed(p: &[Pt]) -> bool {
    p.len() > 2 && p[0] == p[p.len() - 1]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(a: Pt, b: Pt, n: usize) -> Vec<Pt> {
        (0..=n).map(|k| {
            let t = k as f32 / n as f32;
            [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]
        }).collect()
    }

    #[test]
    fn a_line_split_at_a_junction_becomes_one_drag() {
        // A vertical stem split in two at a junction, and an arm off to the side.
        let paths = vec![line([50.0, 0.0], [50.0, 48.0], 48), line([50.0, 51.0], [50.0, 100.0], 49), line([52.0, 50.0], [90.0, 20.0], 40)];
        let out = tidy(paths, 16.0);
        assert_eq!(out.len(), 2, "{out:?}");
        let stem = out.iter().find(|p| p.iter().all(|q| q[0] == 50.0)).expect("one straight stem");
        assert!(len(stem) > 95.0);
    }

    #[test]
    fn an_arm_that_stops_short_is_stretched_onto_the_stem() {
        // A K: a stem, and an arm whose end stops 3 px from it.
        let paths = vec![line([10.0, 0.0], [10.0, 100.0], 100), line([13.0, 50.0], [60.0, 0.0], 50)];
        let out = tidy(paths, 16.0);
        let arm = out.iter().find(|p| p.iter().any(|q| q[0] > 50.0)).unwrap();
        assert!(arm.iter().any(|q| q[0] == 10.0), "the arm reaches the stem: {arm:?}");
    }

    #[test]
    fn a_k_is_a_solid_spine_and_one_bent_stroke_touching_it() {
        // The spine split at the junction, and the "<" traced as two pieces whose ends
        // meet a few px off the spine.
        let paths = vec![
            line([10.0, 0.0], [10.0, 49.0], 49),
            line([10.0, 52.0], [10.0, 100.0], 48),
            line([13.0, 50.0], [60.0, 0.0], 50),
            line([14.0, 52.0], [60.0, 100.0], 50),
        ];
        let out = tidy(paths, 16.0);
        assert_eq!(out.len(), 2, "{out:?}");
        let spine = out.iter().find(|p| p.iter().all(|q| q[0] == 10.0)).expect("a straight spine");
        assert!(len(spine) > 95.0);
        let v = out.iter().find(|p| p.iter().any(|q| q[0] > 50.0)).unwrap();
        // One stroke from the top arm round to the bottom leg, bending at the spine and
        // never crossing it.
        assert!(v.iter().any(|q| q[1] < 5.0) && v.iter().any(|q| q[1] > 95.0), "{v:?}");
        assert!(v.iter().all(|q| q[0] >= 10.0), "{v:?}");
    }

    #[test]
    fn spurs_go_and_dots_stay_as_dabs() {
        let paths = vec![line([0.0, 50.0], [100.0, 50.0], 100), line([40.0, 52.0], [42.0, 56.0], 4), line([200.0, 200.0], [203.0, 200.0], 3)];
        let out = tidy(paths, 16.0);
        assert_eq!(out.len(), 2, "{out:?}");
        assert!(out.iter().any(|p| p.len() == 1 && p[0][0] > 199.0), "the dot is a dab");
    }

    #[test]
    fn a_ring_traced_open_is_closed() {
        let ring: Vec<Pt> = (0..=127).map(|k| {
            let a = k as f32 / 128.0 * std::f32::consts::TAU;
            [100.0 + 40.0 * a.cos(), 100.0 + 40.0 * a.sin()]
        }).collect();
        let out = tidy(vec![ring], 16.0);
        let p = &out[0];
        assert!(dist2(p[0], p[p.len() - 1]) < 1.0, "closed");
    }
}
