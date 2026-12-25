// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! Centre lines of thin shapes: Zhang-Suen thinning, then tracing into polylines.

use crate::geom::Pt;

fn nbrs(i: usize, w: usize, h: usize) -> impl Iterator<Item = usize> {
    let (x, y) = ((i % w) as i64, (i / w) as i64);
    [(0, -1), (1, 0), (0, 1), (-1, 0), (1, -1), (1, 1), (-1, 1), (-1, -1)].into_iter().filter_map(move |(dx, dy)| {
        let (nx, ny) = (x + dx, y + dy);
        (nx >= 0 && ny >= 0 && nx < w as i64 && ny < h as i64).then(|| ny as usize * w + nx as usize)
    })
}

/// One-pixel-wide, 8-connected skeleton of `mask` (Zhang-Suen).
pub fn thin(mask: &[bool], w: usize, h: usize) -> Vec<bool> {
    let mut img = mask.to_vec();
    let at = |img: &[bool], x: usize, y: usize, dx: i64, dy: i64| {
        let (nx, ny) = (x as i64 + dx, y as i64 + dy);
        nx >= 0 && ny >= 0 && nx < w as i64 && ny < h as i64 && img[ny as usize * w + nx as usize]
    };
    let mut del = Vec::new();
    loop {
        let mut changed = false;
        for pass in 0..2 {
            del.clear();
            for (i, _) in img.iter().enumerate().filter(|(_, &v)| v) {
                let (x, y) = (i % w, i / w);
                // P2..P9 clockwise from north.
                let p: [bool; 8] = [(0, -1), (1, -1), (1, 0), (1, 1), (0, 1), (-1, 1), (-1, 0), (-1, -1)]
                    .map(|(dx, dy)| at(&img, x, y, dx, dy));
                let b = p.iter().filter(|&&v| v).count();
                let a = (0..8).filter(|&k| !p[k] && p[(k + 1) % 8]).count();
                let (n, e, s, wst) = (p[0], p[2], p[4], p[6]);
                let ok = if pass == 0 { !(n && e && s) && !(e && s && wst) } else { !(n && e && wst) && !(n && s && wst) };
                if (2..=6).contains(&b) && a == 1 && ok {
                    del.push(i);
                }
            }
            for &i in &del {
                img[i] = false;
            }
            changed |= !del.is_empty();
        }
        if !changed {
            return img;
        }
    }
}

/// Walks unvisited skeleton pixels from `start`, preferring to keep straight.
fn walk(start: usize, left: &mut [bool], w: usize, h: usize) -> Vec<usize> {
    let mut out = Vec::new();
    let (mut cur, mut dir) = (start, None::<(f32, f32)>);
    loop {
        let (cx, cy) = ((cur % w) as f32, (cur / w) as f32);
        let next = nbrs(cur, w, h).filter(|&j| left[j]).max_by(|&a, &b| {
            let score = |j: usize| {
                let (dx, dy) = ((j % w) as f32 - cx, (j / w) as f32 - cy);
                let len = (dx * dx + dy * dy).sqrt();
                dir.map_or(-len, |(ux, uy)| (dx * ux + dy * uy) / len)
            };
            score(a).total_cmp(&score(b))
        });
        let Some(j) = next else { return out };
        left[j] = false;
        dir = Some(((j % w) as f32 - cx, (j / w) as f32 - cy));
        out.push(j);
        cur = j;
    }
}

/// Splits a skeleton into polylines (pixel centres), endpoints first, then loops.
pub fn trace(skel: &[bool], w: usize, h: usize) -> Vec<Vec<Pt>> {
    let mut left = skel.to_vec();
    let mut paths = Vec::new();
    for ends_only in [true, false] {
        for s in 0..w * h {
            if !left[s] || (ends_only && nbrs(s, w, h).filter(|&j| left[j]).count() > 1) {
                continue;
            }
            left[s] = false;
            let fwd = walk(s, &mut left, w, h);
            let back = walk(s, &mut left, w, h);
            let pix = back.iter().rev().chain(std::iter::once(&s)).chain(&fwd);
            paths.push(pix.map(|&i| [(i % w) as f32, (i / w) as f32]).collect());
        }
    }
    paths
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thick_line_thins_to_one_path() {
        let (w, h) = (30, 9);
        let mask: Vec<bool> = (0..w * h).map(|i| (3..6).contains(&(i / w)) && (2..28).contains(&(i % w))).collect();
        let skel = thin(&mask, w, h);
        let paths = trace(&skel, w, h);
        assert_eq!(paths.len(), 1);
        let p = &paths[0];
        assert!(p.len() >= 20, "{p:?}");
        assert!(p.iter().all(|q| q[1] == 4.0), "{p:?}");
    }

    #[test]
    fn ring_is_one_loop() {
        let (w, h) = (21, 21);
        let mask: Vec<bool> = (0..w * h)
            .map(|i| {
                let (x, y) = ((i % w) as f32 - 10.0, (i / w) as f32 - 10.0);
                (6.0..=8.0).contains(&(x * x + y * y).sqrt())
            })
            .collect();
        let paths = trace(&thin(&mask, w, h), w, h);
        let long: Vec<_> = paths.iter().filter(|p| p.len() > 5).collect();
        assert_eq!(long.len(), 1, "{paths:?}");
        assert!(long[0].len() >= 35);
    }
}
