// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! Simple mode's one slider: from fastest (0) to best-looking (1). It sets everything
//! the advanced sliders do, along one sensible path: finer grid, more colours, smaller
//! specks kept, less trimmed and more texture as it goes up.

/// The settings one slider position stands for.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Derived {
    pub detail: f32,
    pub colors: usize,
    pub min_area: usize,
    pub trim: f32,
    pub texture: f32,
}

pub const DEFAULT_QUALITY: f32 = 0.6;

pub fn derive(q: f32) -> Derived {
    let q = q.clamp(0.0, 1.0);
    Derived {
        // 0.5 to 1 (the finest the brush can place), in steps of 0.05.
        detail: ((0.5 + 0.5 * q) * 20.0).round() / 20.0,
        // 12 to 64, evenly on a log scale.
        colors: (12.0 * (64.0f32 / 12.0).powf(q)).round() as usize,
        min_area: if q < 0.34 {
            3
        } else if q < 0.67 {
            2
        } else {
            1
        },
        // Blend: trim 9 (lean) to 1 (keeps nearly every speck), in half steps.
        trim: ((9.0 - 8.0 * q) * 2.0).round() / 2.0,
        texture: 0.5 + q,
    }
}

/// A short line saying what the slider set.
pub fn describe(d: &Derived, blend: bool) -> String {
    let base = format!("detail {:.2}, {} colours, specks under {} cells merged", d.detail, d.colors, d.min_area);
    if blend {
        format!("{base}, trim {}, texture {:.1}", d.trim, d.texture)
    } else {
        base
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_slider_runs_from_fast_to_fine() {
        let (lo, hi) = (derive(0.0), derive(1.0));
        assert_eq!((lo.detail, lo.colors, lo.min_area, lo.trim), (0.5, 12, 3, 9.0));
        assert_eq!((hi.detail, hi.colors, hi.min_area, hi.trim), (1.0, 64, 1, 1.0));
        let steps: Vec<Derived> = (0..=20).map(|i| derive(i as f32 / 20.0)).collect();
        assert!(steps.windows(2).all(|w| w[1].detail >= w[0].detail && w[1].colors >= w[0].colors && w[1].trim <= w[0].trim));
        assert_eq!(derive(-1.0), lo);
    }
}
