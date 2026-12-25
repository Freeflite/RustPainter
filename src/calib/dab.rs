// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! Measures one test dab from before/after canvas screenshots.
//!
//! The size is taken where the change is at least half as strong as at the dab's
//! centre ("half maximum"). The game's bloom makes bright marks on black glow on screen,
//! and the glow is much dimmer than the dab itself, so it drops out.

use super::measure::{diff, Blob};
use image::RgbImage;

/// A change weaker than this at the dab's centre means nothing visible was painted.
const MIN_PEAK: f32 = 40.0;
/// How far from the intended point to look for the dab, in px.
const SEARCH: f32 = 12.0;

pub struct Dab {
    pub diameter: f32,
    pub touches_border: bool,
}

pub fn measure(before: &RgbImage, after: &RgbImage, at: (f32, f32)) -> Option<Dab> {
    let peak = peak_change(before, after, at, 3);
    if peak < MIN_PEAK {
        return None;
    }
    let mask = diff(before, after, (peak * 0.5) as u8);
    let blob: Blob = mask.blob_near(at, SEARCH)?;
    Some(Dab { diameter: blob.diameter(), touches_border: blob.touches_border(mask.w, mask.h) })
}

/// Strongest per-pixel change (largest channel difference) within `r` px of `at`.
fn peak_change(before: &RgbImage, after: &RgbImage, at: (f32, f32), r: i64) -> f32 {
    let (cx, cy) = (at.0.round() as i64, at.1.round() as i64);
    let mut best = 0u8;
    for y in cy - r..=cy + r {
        for x in cx - r..=cx + r {
            if x < 0 || y < 0 || x as u32 >= before.width() || y as u32 >= before.height() {
                continue;
            }
            let (p, q) = (before.get_pixel(x as u32, y as u32).0, after.get_pixel(x as u32, y as u32).0);
            best = best.max((0..3).map(|k| p[k].abs_diff(q[k])).max().unwrap_or(0));
        }
    }
    best as f32
}

#[cfg(test)]
mod tests {
    use super::measure;
    use image::{Rgb, RgbImage};

    #[test]
    fn ignores_a_dim_glow_around_the_dab() {
        let before = RgbImage::from_pixel(80, 80, Rgb([10, 10, 10]));
        let mut after = before.clone();
        for y in 0..80i32 {
            for x in 0..80i32 {
                let d2 = (x - 40) * (x - 40) + (y - 40) * (y - 40);
                if d2 <= 16 {
                    after.put_pixel(x as u32, y as u32, Rgb([250, 250, 250])); // dab: 9 px across
                } else if d2 <= 100 {
                    after.put_pixel(x as u32, y as u32, Rgb([70, 70, 70])); // bloom halo
                }
            }
        }
        let dab = measure(&before, &after, (40.0, 40.0)).expect("dab found");
        assert_eq!(dab.diameter, 9.0);
        assert!(measure(&before, &before, (40.0, 40.0)).is_none());
    }
}
