// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! Which stroke end to paint next from where the brush is.

use crate::geom::{dist2, Pt};

/// Headings favoured, one bit per 32nd of a turn, among stroke ends that are level.
const HEADING: u32 = 0x9E37_79B9;

/// How much farther than the nearest a stroke end may be and still count as level with it.
const LEVEL: f32 = 1.0;

fn favoured(from: Pt, to: Pt) -> bool {
    let turn = (to[1] - from[1]).atan2(to[0] - from[0]) / std::f32::consts::TAU + 0.5;
    (HEADING >> ((turn * 32.0) as u32 & 31)) & 1 == 1
}

/// The next stroke end from `pen` among strokes not yet `used`, as (stroke, reversed,
/// squared distance): the nearest end, or if that isn't in a favoured heading, the nearest
/// level end that is. A level end must also `join` the drag from `pen` just as the
/// nearest would (both continue it, or neither does).
pub(crate) fn next_end(pen: Pt, strokes: &[Vec<Pt>], used: &[bool], join: impl Fn(Pt, Pt) -> bool) -> (usize, bool, f32) {
    let ends = || {
        strokes
            .iter()
            .enumerate()
            .filter(|&(i, s)| !used[i] && !s.is_empty())
            .flat_map(|(i, s)| [(i, false, s[0]), (i, true, s[s.len() - 1])])
            .map(|(i, flip, p)| (i, flip, dist2(pen, p), p))
    };
    let (mut near, mut at) = ((0, false, f32::MAX), pen);
    for (i, flip, d, p) in ends() {
        if d < near.2 {
            (near, at) = ((i, flip, d), p);
        }
    }
    if favoured(pen, at) {
        return near;
    }
    let reach = near.2.sqrt() + LEVEL;
    let mut level: Vec<(usize, bool, f32, Pt)> = ends().filter(|&(_, _, d, p)| d.sqrt() <= reach && favoured(pen, p)).collect();
    if level.is_empty() {
        return near;
    }
    level.sort_by(|a, b| a.2.total_cmp(&b.2));
    let side = join(pen, at);
    level.into_iter().find(|&(_, _, _, p)| join(pen, p) == side).map_or(near, |(i, flip, d, _)| (i, flip, d))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nearest_end_wins_when_others_are_well_behind() {
        let strokes = vec![vec![[10.0, 0.0], [20.0, 0.0]], vec![[0.0, 3.0], [0.0, 9.0]]];
        let (i, flip, d) = next_end([0.0, 0.0], &strokes, &[false, false], |_, _| false);
        assert_eq!((i, flip, d), (1, false, 9.0));
    }

    #[test]
    fn reversed_when_the_far_end_is_nearer() {
        let strokes = vec![vec![[30.0, 0.0], [4.0, 0.0]]];
        assert_eq!(next_end([0.0, 0.0], &strokes, &[false], |_, _| false), (0, true, 16.0));
    }

    #[test]
    fn used_strokes_are_skipped() {
        let strokes = vec![vec![[1.0, 0.0]], vec![[5.0, 0.0]]];
        assert_eq!(next_end([0.0, 0.0], &strokes, &[true, false], |_, _| false).0, 1);
    }

    #[test]
    fn a_level_end_never_lies_beyond_reach() {
        // Every pick is the nearest end or within LEVEL of it, from any heading.
        for k in 0..64 {
            let a = k as f32 / 64.0 * std::f32::consts::TAU;
            let strokes: Vec<Vec<Pt>> = (0..6).map(|j| {
                let (r, t) = (5.0 + j as f32 * 0.3, a + j as f32 * 1.1);
                vec![[r * t.cos(), r * t.sin()]]
            }).collect();
            let (_, _, d) = next_end([0.0, 0.0], &strokes, &[false; 6], |_, _| false);
            assert!(d.sqrt() <= 5.0 + LEVEL + 1e-4);
        }
    }

    #[test]
    fn a_level_end_joins_just_as_the_nearest_would() {
        for k in 0..64 {
            let a = k as f32 / 64.0 * std::f32::consts::TAU;
            let strokes = vec![vec![[0.9 * a.cos(), 0.9 * a.sin()]], vec![[1.5 * (a + 2.0).cos(), 1.5 * (a + 2.0).sin()]]];
            let (i, _, _) = next_end([0.0, 0.0], &strokes, &[false; 2], |a, b| dist2(a, b) <= 1.0);
            assert_eq!(i, 0, "the nearest is within 1 cell and the other isn't, at heading {k}");
        }
    }
}
