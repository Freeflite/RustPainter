// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! Joining traced pieces into drags: first pieces that carry straight on through a
//! junction (straightest first; a piece meeting its own start closes into a loop), then
//! any two ends still meeting (closest first: a K's "<", a V). Each end joins at most
//! once; the joined pieces are then walked into chains.

use super::tube_joins::{end_pt, out_dir, Near, MEET, STRAIGHT};
use crate::geom::{dist2, Pt};
use std::collections::HashMap;

/// Joins pieces whose ends meet. First those that carry straight on (straightest first;
/// a piece meeting its own start closes into a loop), then any two ends still meeting
/// (closest first). Each end joins at most once; the joined pieces are then walked into
/// chains.
pub(super) fn join(paths: Vec<Vec<Pt>>) -> Vec<Vec<Pt>> {
    let n = paths.len();
    // End e is end e % 2 (0 = start, 1 = last point) of piece e / 2.
    let at = |e: usize| end_pt(&paths[e / 2], e % 2);
    let mut buckets: HashMap<(i32, i32), Vec<usize>> = HashMap::new();
    for e in 0..2 * n {
        buckets.entry(Near::key(at(e), MEET)).or_default().push(e);
    }
    // Every pair of ends that meet: (turn, gap, e1, e2).
    let mut pairs: Vec<(f32, f32, usize, usize)> = Vec::new();
    for e in 0..2 * n {
        let (kx, ky) = Near::key(at(e), MEET);
        for k in (-1..=1).flat_map(|dy| (-1..=1).map(move |dx| (kx + dx, ky + dy))) {
            for &f in buckets.get(&k).into_iter().flatten() {
                let same = e / 2 == f / 2;
                if f <= e || (same && paths[e / 2].len() < 4) {
                    continue;
                }
                let gap = dist2(at(e), at(f));
                if gap > MEET * MEET {
                    continue;
                }
                let (da, db) = (out_dir(&paths[e / 2], e % 2), out_dir(&paths[f / 2], f % 2));
                pairs.push((da[0] * db[0] + da[1] * db[1], gap, e, f));
            }
        }
    }
    let mut mate: Vec<Option<usize>> = vec![None; 2 * n];
    // Carrying straight on: the two ends point at each other.
    pairs.sort_by(|a, b| a.0.total_cmp(&b.0));
    for &(_, _, e, f) in pairs.iter().filter(|p| p.0 <= -STRAIGHT) {
        if mate[e].is_none() && mate[f].is_none() {
            (mate[e], mate[f]) = (Some(f), Some(e));
        }
    }
    // Then bends (a K's "<", a V), between different pieces.
    pairs.sort_by(|a, b| a.1.total_cmp(&b.1));
    for &(_, _, e, f) in pairs.iter().filter(|p| p.2 / 2 != p.3 / 2) {
        if mate[e].is_none() && mate[f].is_none() {
            (mate[e], mate[f]) = (Some(f), Some(e));
        }
    }
    chains(&paths, &mate)
}

/// Walks joined pieces into drags: from each free end through every join, then whatever
/// is left over is a loop.
fn chains(paths: &[Vec<Pt>], mate: &[Option<usize>]) -> Vec<Vec<Pt>> {
    let mut used = vec![false; paths.len()];
    let mut out = Vec::new();
    let walk = |start: usize, used: &mut Vec<bool>| {
        let mut chain: Vec<Pt> = Vec::new();
        let mut enter = start;
        loop {
            let piece = enter / 2;
            if used[piece] {
                break;
            }
            used[piece] = true;
            let p = &paths[piece];
            if enter.is_multiple_of(2) {
                chain.extend(p.iter().copied());
            } else {
                chain.extend(p.iter().rev().copied());
            }
            match mate[enter ^ 1] {
                Some(next) => enter = next,
                None => break,
            }
        }
        chain
    };
    for e in 0..mate.len() {
        if mate[e].is_none() && !used[e / 2] {
            out.push(walk(e, &mut used));
        }
    }
    for piece in 0..paths.len() {
        if !used[piece] {
            let mut lp = walk(2 * piece, &mut used);
            if let Some(&first) = lp.first() {
                lp.push(first);
            }
            out.push(lp);
        }
    }
    out
}

