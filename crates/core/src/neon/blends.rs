// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! Anti-aliased edges: where a shape fades into its neighbour (red into a white
//! background, say) the in-between colours can win palette entries of their own, which
//! would become thin rings of an extra colour around every shape. An entry that is
//! nearly all edge cells and lies between two other colours (or a colour and the
//! background, or black) is folded into its neighbours, cell by cell.

use super::colors::Indexed;
use super::regions::nbrs;
use crate::color::{dist2, nearest, oklab, Lab};

/// Share of an entry's cells that must touch another colour for it to be a blend.
const EDGE_SHARE: f32 = 0.7;
/// How close (Oklab) to the line between two colours a blend lies.
const BETWEEN_TOL: f32 = 0.05;

/// Folds blend entries away. `ends` are extra colours shapes may fade into (background
/// colours, black). Blend entries are left unused, for `colors::finish` to drop.
pub(super) fn fold_blends(q: &mut Indexed, w: usize, h: usize, ends: &[Lab]) {
    let n = q.palette.len();
    let labs: Vec<Lab> = q.palette.iter().map(|&c| oklab(c)).collect();
    let (mut total, mut edge) = (vec![0usize; n], vec![0usize; n]);
    for f in &q.frames {
        for (i, &v) in f.iter().enumerate() {
            if (v as usize) < n {
                total[v as usize] += 1;
                edge[v as usize] += usize::from(nbrs(i, w, h, true).any(|j| f[j] != v));
            }
        }
    }
    let blend: Vec<bool> = (0..n)
        .map(|e| total[e] > 0 && edge[e] as f32 >= EDGE_SHARE * total[e] as f32 && between(e, &labs, ends))
        .collect();
    if blend.iter().any(|&b| b) {
        for f in &mut q.frames {
            fold(f, w, h, &blend, &labs);
        }
    }
}

/// Whether colour `e` lies (nearly) on the line between two other colours.
fn between(e: usize, labs: &[Lab], ends: &[Lab]) -> bool {
    let others: Vec<Lab> = labs.iter().enumerate().filter(|&(i, _)| i != e).map(|(_, &l)| l).chain(ends.iter().copied()).collect();
    let tol2 = BETWEEN_TOL * BETWEEN_TOL;
    (0..others.len()).any(|a| (a + 1..others.len()).any(|b| seg_dist2(labs[e], others[a], others[b]) <= tol2))
}

fn seg_dist2(p: Lab, a: Lab, b: Lab) -> f32 {
    let ab: Lab = std::array::from_fn(|k| b[k] - a[k]);
    let len2 = dist2(a, b);
    let t = if len2 > 0.0 { ((0..3).map(|k| (p[k] - a[k]) * ab[k]).sum::<f32>() / len2).clamp(0.0, 1.0) } else { 0.0 };
    dist2(p, std::array::from_fn(|k| a[k] + t * ab[k]))
}

/// Gives each blend cell the most common non-blend colour around it (off included),
/// working inwards; cells left over get the nearest non-blend colour.
fn fold(f: &mut [u16], w: usize, h: usize, blend: &[bool], labs: &[Lab]) {
    let n = blend.len();
    let is_blend = |v: u16| (v as usize) < n && blend[v as usize];
    for _ in 0..8 {
        let snap = f.to_vec();
        let mut changed = false;
        for (i, v) in f.iter_mut().enumerate() {
            if !is_blend(snap[i]) {
                continue;
            }
            let mut tally: Vec<(u16, u32)> = Vec::new();
            for j in nbrs(i, w, h, true).filter(|&j| !is_blend(snap[j])) {
                match tally.iter_mut().find(|t| t.0 == snap[j]) {
                    Some(t) => t.1 += 1,
                    None => tally.push((snap[j], 1)),
                }
            }
            if let Some(best) = tally.iter().max_by_key(|t| t.1) {
                *v = best.0;
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
    let keep: Vec<usize> = (0..n).filter(|&i| !blend[i]).collect();
    let keep_labs: Vec<Lab> = keep.iter().map(|&i| labs[i]).collect();
    for v in f.iter_mut().filter(|v| is_blend(**v)) {
        *v = if keep.is_empty() { n as u16 } else { keep[nearest(&keep_labs, labs[*v as usize])] as u16 };
    }
}
