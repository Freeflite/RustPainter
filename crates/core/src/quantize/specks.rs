// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! Cleanup of the index image: speck removal and palette compaction.

use crate::color::Rgb;

fn nbrs8(i: usize, w: usize, h: usize) -> impl Iterator<Item = usize> {
    let (x, y) = ((i % w) as i64, (i / w) as i64);
    (-1i64..=1)
        .flat_map(|dy| (-1i64..=1).map(move |dx| (dx, dy)))
        .filter(|&(dx, dy)| dx != 0 || dy != 0)
        .filter_map(move |(dx, dy)| {
            let (nx, ny) = (x + dx, y + dy);
            if nx < 0 || ny < 0 || nx >= w as i64 || ny >= h as i64 {
                None
            } else {
                Some(ny as usize * w + nx as usize)
            }
        })
}

/// Merges same-color specks (8-connected) smaller than `min_area` into the most
/// common neighboring color.
pub(super) fn remove_specks(idx: &mut [u16], w: usize, h: usize, min_area: usize) {
    let n = w * h;
    let mut seen = vec![0u32; n];
    let mut stack = Vec::new();
    let mut comp = Vec::new();
    for gen in 1..=4u32 {
        let mut changed = false;
        for s in 0..n {
            if seen[s] == gen {
                continue;
            }
            let col = idx[s];
            comp.clear();
            stack.push(s);
            seen[s] = gen;
            while let Some(i) = stack.pop() {
                comp.push(i);
                for j in nbrs8(i, w, h) {
                    if seen[j] != gen && idx[j] == col {
                        seen[j] = gen;
                        stack.push(j);
                    }
                }
            }
            if comp.len() >= min_area {
                continue;
            }
            let mut tally: Vec<(u16, u32)> = Vec::new();
            for &i in &comp {
                for j in nbrs8(i, w, h) {
                    let c = idx[j];
                    if c == col {
                        continue;
                    }
                    match tally.iter_mut().find(|t| t.0 == c) {
                        Some(t) => t.1 += 1,
                        None => tally.push((c, 1)),
                    }
                }
            }
            if let Some(&(best, _)) = tally.iter().max_by_key(|t| t.1) {
                for &i in &comp {
                    idx[i] = best;
                }
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
}

/// Drops unused palette entries and renumbers the index.
pub(super) fn compact(palette: &mut Vec<Rgb>, index: &mut [u16]) {
    let mut used = vec![false; palette.len()];
    for &i in index.iter() {
        used[i as usize] = true;
    }
    let mut remap = vec![u16::MAX; palette.len()];
    let mut out = Vec::new();
    for (i, &c) in palette.iter().enumerate() {
        if used[i] {
            remap[i] = out.len() as u16;
            out.push(c);
        }
    }
    for v in index.iter_mut() {
        *v = remap[*v as usize];
    }
    *palette = out;
}
