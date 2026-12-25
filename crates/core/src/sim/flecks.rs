// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! Where a textured brush's flecks land: a fixed hash per pixel, so the planner's canvas
//! and the preview paint the very same flecks. Splatters draw new flecks for every dab
//! of every stroke; the rough brush stamps the same pattern around each dab's centre.

use crate::geom::Pt;
use crate::planner::Step;

fn mix(mut z: u64) -> u64 {
    z = z.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// A number in 0..1 from a key.
fn unit(key: u64) -> f32 {
    (mix(key) >> 40) as f32 / (1u64 << 24) as f32
}

fn pair(x: i64, y: i64) -> u64 {
    (x as u64 & 0xFFFF_FFFF) | ((y as u64) << 32)
}

/// A seed for one stroke: its settings and points.
pub fn stroke_seed(step: &Step, pts: &[Pt]) -> u64 {
    let start = mix((step.color as u64) ^ ((step.radius.to_bits() as u64) << 24) ^ ((step.opacity.to_bits() as u64) << 40));
    pts.iter().fold(start, |h, p| mix(h ^ pair(p[0].to_bits() as i64, p[1].to_bits() as i64)))
}

/// Whether dab `k` of the stroke seeded `seed`, centred at `c`, paints pixel (x, y),
/// which it does with `chance`.
pub fn lands(random: bool, seed: u64, k: usize, c: Pt, x: i64, y: i64, chance: f32) -> bool {
    if chance >= 1.0 {
        return true;
    }
    let key = if random {
        mix(seed ^ k as u64) ^ pair(x, y)
    } else {
        pair(x - c[0].round() as i64, y - c[1].round() as i64)
    };
    unit(key) < chance
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flecks_land_as_often_as_their_chance() {
        let n = 20_000;
        let hits = (0..n).filter(|&i| lands(true, 7, 0, [0.0, 0.0], i % 200, i / 200, 0.3)).count();
        assert!((hits as f32 / n as f32 - 0.3).abs() < 0.02, "{hits}");
    }

    #[test]
    fn rough_stamps_repeat_and_splatters_do_not() {
        let at = |random: bool, seed: u64, c: Pt| (0..400).map(|i| lands(random, seed, 0, c, c[0] as i64 + i % 20, c[1] as i64 + i / 20, 0.5)).collect::<Vec<_>>();
        assert_eq!(at(false, 1, [10.0, 10.0]), at(false, 2, [50.0, 30.0]));
        assert_ne!(at(true, 1, [10.0, 10.0]), at(true, 2, [10.0, 10.0]));
    }
}
