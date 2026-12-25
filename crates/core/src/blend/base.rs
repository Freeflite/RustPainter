// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! The flat base: the palette merged down to fewer colours. A merge moves one colour's
//! pixels to another palette colour: a near-identical one, or one glazes can turn it
//! back into. That needs a broad area (glazes can't pick out an eye or a thin line) of
//! (nearly) a shade some palette colour glazed over its new colour gives. The
//! cheapest merge goes first: the least error left after glazing per second its flat
//! layer took. Glazes win back more in broad areas of one colour (shading, halos) than
//! in thin lines and specks. Merging stops at a set count, or when the cheapest merge
//! costs more error per second than glazes must earn.

use super::recover::RECOVERABLE;
use crate::color::{dist2, oklab, Lab, Rgb};

/// Colours this close (Oklab) may always merge.
const NEAR: f32 = 0.05;
/// Farther merges need a colour covering at least this share of the canvas...
const MIN_SHARE: f32 = 0.01;
/// ...in fairly solid areas (see `recover::coherence`).
const MIN_COHERENCE: f32 = 0.2;

/// The colours. `counts[c]`: pixels colour `c` paints; `secs[c]`: seconds its flat
/// layer takes; `coherence` and `shades` from `recover`.
pub struct Colors<'a> {
    /// Canvas pixels.
    pub pixels: usize,
    pub palette: &'a [Rgb],
    pub counts: &'a [usize],
    pub secs: &'a [f64],
    pub coherence: &'a [f32],
    pub shades: &'a [f32],
}

/// When to stop merging.
pub struct Limits {
    /// Colours to keep (0 = merge by price, down to `min_keep`).
    pub keep: usize,
    pub min_keep: usize,
    /// Most error (summed Oklab distance) a merge may add per second it saves.
    pub per_second: f64,
    /// Most Oklab distance between a broad merged colour and the nearest glaze mix.
    pub max_shade: f32,
}

/// Merges colours as `lim` allows. Returns each colour's base colour.
pub fn merge(c: &Colors, lim: &Limits) -> Vec<usize> {
    let n = c.palette.len();
    let labs: Vec<Lab> = c.palette.iter().map(|&p| oklab(p)).collect();
    // Error left after glazing when the pixels of colour m are painted `to`.
    let cost = |m: usize, to: usize| {
        let (d, s) = (dist2(labs[m], labs[to]).sqrt(), c.shades[m * n + to]);
        c.counts[m] as f64 * (d - RECOVERABLE * c.coherence[m] * (d - s)) as f64
    };
    let allowed = |m: usize, to: usize| {
        let broad = c.counts[m] as f32 >= MIN_SHARE * c.pixels as f32 && c.coherence[m] >= MIN_COHERENCE;
        dist2(labs[m], labs[to]) <= NEAR * NEAR || (broad && c.shades[m * n + to] <= lim.max_shade)
    };
    // Groups: (colour painted, members).
    let mut groups: Vec<(usize, Vec<usize>)> = (0..n).map(|k| (k, vec![k])).collect();
    let floor = if lim.keep > 0 { lim.keep } else { lim.min_keep }.max(1);
    while groups.len() > floor {
        // (error per second saved, group, into)
        let mut best: Option<(f64, usize, usize)> = None;
        for (g, (rep, members)) in groups.iter().enumerate() {
            let here: f64 = members.iter().map(|&m| cost(m, *rep)).sum();
            for (t, (to, _)) in groups.iter().enumerate().filter(|&(t, _)| t != g) {
                if !members.iter().all(|&m| allowed(m, *to)) {
                    continue;
                }
                let added = members.iter().map(|&m| cost(m, *to)).sum::<f64>() - here;
                let per_s = added.max(0.0) / c.secs[*rep].max(1e-3);
                if best.is_none_or(|b| per_s < b.0) {
                    best = Some((per_s, g, t));
                }
            }
        }
        let Some((per_s, g, t)) = best else { break };
        if lim.keep == 0 && per_s > lim.per_second {
            break;
        }
        let (_, gone) = groups.swap_remove(g);
        let t = if t == groups.len() { g } else { t };
        groups[t].1.extend(gone);
    }
    let mut map: Vec<usize> = (0..n).collect();
    for (rep, members) in &groups {
        for &m in members {
            map[m] = *rep;
        }
    }
    map
}

#[cfg(test)]
mod tests {
    use super::super::recover::shade_table;
    use super::*;

    #[test]
    fn slow_close_colours_merge_first() {
        // Two near-identical blues, a distant red, a third blue; the second is slow to paint.
        let palette: Vec<Rgb> = vec![[20, 40, 200], [24, 44, 196], [220, 20, 20], [30, 50, 190]];
        let shades = shade_table(&palette, 0.45);
        let c = Colors { pixels: 2000, palette: &palette, counts: &[1000, 300, 500, 50], secs: &[5.0, 60.0, 10.0, 1.0], coherence: &[0.5; 4], shades: &shades };
        let lim = |keep, per_second| Limits { keep, min_keep: 1, per_second, max_shade: 0.05 };
        assert_eq!(merge(&c, &lim(3, 0.0)), vec![0, 0, 2, 3]);
        assert_eq!(merge(&c, &lim(2, 0.0)), vec![0, 0, 2, 0]);
        assert_eq!(merge(&c, &lim(4, 0.0)), vec![0, 1, 2, 3]);
        // No glaze over blue makes red: it stays, whatever the count.
        assert_eq!(merge(&c, &lim(1, 0.0)), vec![0, 0, 2, 0]);
        // By price: the blues merge while that's cheap enough.
        assert_eq!(merge(&c, &lim(0, 1e9)), vec![0, 0, 2, 0]);
        assert_eq!(merge(&c, &lim(0, 1e-6)), vec![0, 1, 2, 3]);
        // A dim red is a glaze of red over black, but only merges if it's broad.
        let palette: Vec<Rgb> = vec![[0, 0, 0], [200, 30, 30], [60, 9, 9]];
        let shades = shade_table(&palette, 0.45);
        let mut c = Colors { pixels: 1000, palette: &palette, counts: &[500, 300, 200], secs: &[5.0, 5.0, 5.0], coherence: &[0.5; 3], shades: &shades };
        assert_eq!(merge(&c, &lim(2, 0.0)), vec![0, 1, 0]);
        c.coherence = &[0.5, 0.5, 0.1];
        assert_eq!(merge(&c, &lim(2, 0.0)), vec![0, 1, 2]);
    }
}
