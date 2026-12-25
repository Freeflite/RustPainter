// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! Connected regions on the grid: neighbours of a cell, groups of connected cells that
//! share a key, and the most common colour around a group.

/// The 4 or 8 neighbours of cell `i` that lie on the grid.
pub(super) fn nbrs(i: usize, w: usize, h: usize, eight: bool) -> impl Iterator<Item = usize> {
    const D: [(i64, i64); 8] = [(0, -1), (1, 0), (0, 1), (-1, 0), (1, -1), (1, 1), (-1, 1), (-1, -1)];
    let (x, y) = ((i % w) as i64, (i / w) as i64);
    D[..if eight { 8 } else { 4 }].iter().filter_map(move |&(dx, dy)| {
        let (nx, ny) = (x + dx, y + dy);
        (nx >= 0 && ny >= 0 && nx < w as i64 && ny < h as i64).then(|| ny as usize * w + nx as usize)
    })
}

/// Groups of connected cells with equal keys (cells whose key is None belong to none).
pub(super) fn regions(w: usize, h: usize, eight: bool, key: impl Fn(usize) -> Option<u32>) -> Vec<Vec<usize>> {
    let mut seen = vec![false; w * h];
    let mut out = Vec::new();
    let mut stack = Vec::new();
    for s in 0..w * h {
        if seen[s] {
            continue;
        }
        let Some(k) = key(s) else { continue };
        seen[s] = true;
        stack.push(s);
        let mut group = Vec::new();
        while let Some(i) = stack.pop() {
            group.push(i);
            for j in nbrs(i, w, h, eight) {
                if !seen[j] && key(j) == Some(k) {
                    seen[j] = true;
                    stack.push(j);
                }
            }
        }
        out.push(group);
    }
    out
}

/// Whether any cell of the group lies on the grid's edge.
pub(super) fn touches_edge(group: &[usize], w: usize, h: usize) -> bool {
    group.iter().any(|&i| {
        let (x, y) = (i % w, i / w);
        x == 0 || y == 0 || x + 1 == w || y + 1 == h
    })
}

/// The most common value of `idx` next to the group (8 neighbours) among those `ok`
/// accepts, other than the group's own value.
pub(super) fn majority_around(group: &[usize], idx: &[u16], w: usize, h: usize, ok: impl Fn(u16) -> bool) -> Option<u16> {
    let own = idx[group[0]];
    let mut tally: Vec<(u16, u32)> = Vec::new();
    for &i in group {
        for j in nbrs(i, w, h, true) {
            let v = idx[j];
            if v == own || !ok(v) {
                continue;
            }
            match tally.iter_mut().find(|t| t.0 == v) {
                Some(t) => t.1 += 1,
                None => tally.push((v, 1)),
            }
        }
    }
    tally.iter().max_by_key(|t| t.1).map(|t| t.0)
}
