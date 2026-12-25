// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! Palette selection: color binning, k-means, fixed-palette reduction.

use crate::color::{dist2, nearest, oklab, Lab, Rgb};

/// Groups pixels into 6-bit-per-channel bins: (mean color in Oklab, pixel count).
#[allow(clippy::needless_range_loop)]
pub(super) fn bin_colors(px: &[Rgb]) -> (Vec<Lab>, Vec<f32>) {
    let mut acc = vec![([0u64; 3], 0u32); 1 << 18];
    for c in px {
        let key = ((c[0] as usize >> 2) << 12) | ((c[1] as usize >> 2) << 6) | (c[2] as usize >> 2);
        let e = &mut acc[key];
        for k in 0..3 {
            e.0[k] += c[k] as u64;
        }
        e.1 += 1;
    }
    let mut labs = Vec::new();
    let mut counts = Vec::new();
    for (s, n) in acc {
        if n > 0 {
            let n64 = n as u64;
            labs.push(oklab([(s[0] / n64) as u8, (s[1] / n64) as u8, (s[2] / n64) as u8]));
            counts.push(n as f32);
        }
    }
    (labs, counts)
}

/// Weighted k-means in Oklab. Weights are sqrt(pixel count) so small but vivid
/// accents (neon lines, highlights) get their own colors instead of being drowned
/// out by the background.
pub(super) fn kmeans(labs: &[Lab], counts: &[f32], k: usize) -> Vec<Lab> {
    let wts: Vec<f32> = counts.iter().map(|c| c.sqrt()).collect();
    let k = k.min(labs.len()).max(1);
    let first = (0..labs.len()).max_by(|&a, &b| wts[a].total_cmp(&wts[b])).unwrap();
    let mut centers = vec![labs[first]];
    let mut d: Vec<f32> = labs.iter().map(|&l| dist2(l, centers[0])).collect();
    while centers.len() < k {
        let next = (0..labs.len()).max_by(|&a, &b| (wts[a] * d[a]).total_cmp(&(wts[b] * d[b]))).unwrap();
        if d[next] <= 0.0 {
            break;
        }
        centers.push(labs[next]);
        for i in 0..labs.len() {
            d[i] = d[i].min(dist2(labs[i], labs[next]));
        }
    }
    let mut assign = vec![usize::MAX; labs.len()];
    for _ in 0..50 {
        let mut changed = false;
        for i in 0..labs.len() {
            let a = nearest(&centers, labs[i]);
            if a != assign[i] {
                assign[i] = a;
                changed = true;
            }
        }
        let mut sum = vec![[0f64; 3]; centers.len()];
        let mut wsum = vec![0f64; centers.len()];
        for i in 0..labs.len() {
            let a = assign[i];
            let wt = wts[i] as f64;
            for c in 0..3 {
                sum[a][c] += labs[i][c] as f64 * wt;
            }
            wsum[a] += wt;
        }
        for j in 0..centers.len() {
            if wsum[j] > 0.0 {
                centers[j] = [
                    (sum[j][0] / wsum[j]) as f32,
                    (sum[j][1] / wsum[j]) as f32,
                    (sum[j][2] / wsum[j]) as f32,
                ];
            }
        }
        if !changed {
            break;
        }
    }
    centers
}

/// Picks the `max` most useful colors from a fixed palette by repeatedly dropping
/// the least-used one.
pub(super) fn reduce_fixed(labs: &[Lab], counts: &[f32], fixed: &[Rgb], max: usize) -> Vec<Rgb> {
    let fl: Vec<Lab> = fixed.iter().map(|&c| oklab(c)).collect();
    let mut active: Vec<usize> = (0..fixed.len()).collect();
    loop {
        let al: Vec<Lab> = active.iter().map(|&i| fl[i]).collect();
        let mut used = vec![0f32; active.len()];
        for (l, c) in labs.iter().zip(counts) {
            used[nearest(&al, *l)] += c;
        }
        let mut keep: Vec<usize> = (0..active.len()).filter(|&j| used[j] > 0.0).collect();
        if keep.len() <= max {
            return keep.iter().map(|&j| fixed[active[j]]).collect();
        }
        let worst = *keep.iter().min_by(|&&a, &&b| used[a].total_cmp(&used[b])).unwrap();
        keep.retain(|&j| j != worst);
        active = keep.iter().map(|&j| active[j]).collect();
    }
}

pub(super) fn dedupe(p: Vec<Rgb>) -> Vec<Rgb> {
    let mut out: Vec<Rgb> = Vec::new();
    for c in p {
        if !out.contains(&c) {
            out.push(c);
        }
    }
    out
}
