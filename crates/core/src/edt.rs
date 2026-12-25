// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! Distance transforms: exact Euclidean (Felzenszwalb & Huttenlocher, 2012) for round
//! brushes and chessboard for square ones.

use crate::geom::Tip;

const INF: f32 = 1e20;

/// Squared distance to the nearest `feature` pixel, measured the way `tip` covers pixels.
pub fn dist_sq(feature: &[bool], w: usize, h: usize, tip: Tip) -> Vec<f32> {
    match tip {
        Tip::Round => edt_sq(feature, w, h),
        Tip::Square => chessboard_sq(feature, w, h),
    }
}

/// Squared chessboard distance (max of |dx|, |dy|) to the nearest `feature` pixel,
/// by the exact two-pass 3x3 chamfer.
pub fn chessboard_sq(feature: &[bool], w: usize, h: usize) -> Vec<f32> {
    const FAR: u32 = u32::MAX / 2;
    let mut d: Vec<u32> = feature.iter().map(|&f| if f { 0 } else { FAR }).collect();
    let at = |x: i64, y: i64| (x >= 0 && y >= 0 && (x as usize) < w && (y as usize) < h).then(|| y as usize * w + x as usize);
    let passes: [(bool, [(i64, i64); 4]); 2] =
        [(true, [(-1, 0), (-1, -1), (0, -1), (1, -1)]), (false, [(1, 0), (1, 1), (0, 1), (-1, 1)])];
    for (forward, nbrs) in passes {
        for k in 0..w * h {
            let i = if forward { k } else { w * h - 1 - k };
            let (x, y) = ((i % w) as i64, (i / w) as i64);
            for (dx, dy) in nbrs {
                if let Some(j) = at(x + dx, y + dy) {
                    d[i] = d[i].min(d[j].saturating_add(1));
                }
            }
        }
    }
    d.into_iter().map(|v| if v >= FAR { INF } else { (v as f32) * (v as f32) }).collect()
}

/// Squared distance from every pixel to the nearest pixel where `feature` is true.
/// With no feature pixels at all, every distance is ~1e20.
pub fn edt_sq(feature: &[bool], w: usize, h: usize) -> Vec<f32> {
    let mut g: Vec<f32> = feature.iter().map(|&f| if f { 0.0 } else { INF }).collect();
    let n = w.max(h);
    let mut f = vec![0f32; n];
    let mut d = vec![0f32; n];
    let mut v = vec![0usize; n];
    let mut z = vec![0f32; n + 1];
    for x in 0..w {
        for y in 0..h {
            f[y] = g[y * w + x];
        }
        dt1d(&f[..h], &mut d[..h], &mut v, &mut z);
        for y in 0..h {
            g[y * w + x] = d[y];
        }
    }
    for y in 0..h {
        f[..w].copy_from_slice(&g[y * w..(y + 1) * w]);
        dt1d(&f[..w], &mut d[..w], &mut v, &mut z);
        g[y * w..(y + 1) * w].copy_from_slice(&d[..w]);
    }
    g
}

fn dt1d(f: &[f32], d: &mut [f32], v: &mut [usize], z: &mut [f32]) {
    let n = f.len();
    if n == 0 {
        return;
    }
    let sq = |q: usize| (q * q) as f32;
    let inter = |q: usize, p: usize| ((f[q] + sq(q)) - (f[p] + sq(p))) / (2.0 * q as f32 - 2.0 * p as f32);
    let mut k = 0usize;
    v[0] = 0;
    z[0] = -INF;
    z[1] = INF;
    for q in 1..n {
        let mut s = inter(q, v[k]);
        while k > 0 && s <= z[k] {
            k -= 1;
            s = inter(q, v[k]);
        }
        k += 1;
        v[k] = q;
        z[k] = s;
        z[k + 1] = INF;
    }
    k = 0;
    for (q, dq) in d.iter_mut().enumerate().take(n) {
        while z[k + 1] < q as f32 {
            k += 1;
        }
        let o = q as f32 - v[k] as f32;
        *dq = o * o + f[v[k]];
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_brute_force() {
        let (w, h) = (13, 9);
        let feat: Vec<bool> = (0..w * h).map(|i| i % 17 == 3 || i == 50).collect();
        let got = edt_sq(&feat, w, h);
        for y in 0..h {
            for x in 0..w {
                let mut best = f32::MAX;
                #[allow(clippy::needless_range_loop)]
                for j in 0..w * h {
                    if feat[j] {
                        let (fx, fy) = ((j % w) as f32, (j / w) as f32);
                        best = best.min((fx - x as f32).powi(2) + (fy - y as f32).powi(2));
                    }
                }
                assert_eq!(got[y * w + x], best, "at {x},{y}");
            }
        }
    }

    #[test]
    fn chessboard_matches_brute_force() {
        let (w, h) = (13, 9);
        let feat: Vec<bool> = (0..w * h).map(|i| i % 17 == 3 || i == 50).collect();
        let got = chessboard_sq(&feat, w, h);
        for y in 0..h as i64 {
            for x in 0..w as i64 {
                let best = (0..w * h)
                    .filter(|&j| feat[j])
                    .map(|j| ((j % w) as i64 - x).abs().max((j / w) as i64 - y).max(y - (j / w) as i64))
                    .min()
                    .unwrap();
                assert_eq!(got[(y * w as i64 + x) as usize], (best * best) as f32, "at {x},{y}");
            }
        }
    }
}
