// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! Colour schemes to paint an image in: as it is, in shades of grey, or in one phosphor
//! colour like an old terminal monitor (green or amber). Every pixel keeps its
//! lightness (Oklab L) and takes the scheme's hue: none for grey; for a phosphor, most
//! colour in the bright mid-tones, a little in the highlights (they glow pale), and
//! never more than the screen can show.

use crate::color::{in_gamut, oklab, oklab_to_rgb, Rgb};
use image::RgbImage;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Tone {
    /// The image's own colours.
    #[default]
    Color,
    /// Shades of grey.
    Grey,
    /// Green phosphor, like an old green-screen terminal.
    Green,
    /// Amber phosphor, the same in orange.
    Amber,
}

/// The classic phosphor colours: P1 green and P3 amber.
const GREEN: Rgb = [0x33, 0xFF, 0x33];
const AMBER: Rgb = [0xFF, 0xB0, 0x00];
/// The darkest a phosphor screen gets (Oklab L): its glass is never quite black.
const FLOOR: f32 = 0.06;

/// The phosphor's colour at lightness `l` (0..1 in the image, lifted onto the floor).
fn phosphor(p: Rgb, l: f32) -> Rgb {
    let c = oklab(p);
    let chroma = c[1].hypot(c[2]);
    let (ua, ub) = (c[1] / chroma, c[2] / chroma);
    let l = FLOOR + (1.0 - FLOOR) * l.clamp(0.0, 1.0);
    // Full colour from L 0.7 up to 0.75, fading in below and to a pale tint above.
    let want = chroma * (l / 0.7).min(1.0) * (0.3 + 0.7 * ((1.0 - l) / 0.25).min(1.0));
    // The most of that the screen can show at this lightness.
    let (mut lo, mut hi) = (0.0f32, want);
    if !in_gamut([l, hi * ua, hi * ub]) {
        for _ in 0..20 {
            let mid = (lo + hi) / 2.0;
            if in_gamut([l, mid * ua, mid * ub]) {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        hi = lo;
    }
    oklab_to_rgb([l, hi * ua, hi * ub])
}

impl Tone {
    /// One colour in this scheme.
    pub fn apply_px(self, c: Rgb) -> Rgb {
        let l = oklab(c)[0];
        match self {
            Tone::Color => c,
            Tone::Grey => oklab_to_rgb([l, 0.0, 0.0]),
            Tone::Green => phosphor(GREEN, l),
            Tone::Amber => phosphor(AMBER, l),
        }
    }

    /// The whole image in this scheme.
    pub fn apply(self, img: &RgbImage) -> RgbImage {
        if self == Tone::Color {
            return img.clone();
        }
        let mut out = img.clone();
        out.pixels_mut().for_each(|p| p.0 = self.apply_px(p.0));
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grey_keeps_lightness_and_drops_colour() {
        for c in [[200, 40, 30], [20, 160, 220], [128, 128, 128], [255, 255, 255], [0, 0, 0]] {
            let g = Tone::Grey.apply_px(c);
            assert!((g[0] as i32 - g[1] as i32).abs() <= 1 && (g[1] as i32 - g[2] as i32).abs() <= 1, "{g:?}");
            assert!((oklab(g)[0] - oklab(c)[0]).abs() < 0.01, "{c:?} -> {g:?}");
        }
    }

    #[test]
    fn phosphors_keep_lightness_and_their_hue() {
        for (tone, p) in [(Tone::Green, GREEN), (Tone::Amber, AMBER)] {
            let hue = |c: Rgb| oklab(c)[2].atan2(oklab(c)[1]);
            for v in (0..=255).step_by(15) {
                let c = tone.apply_px([v as u8; 3]);
                let (l_in, l_out) = (oklab([v as u8; 3])[0], oklab(c)[0]);
                assert!((l_out - (FLOOR + (1.0 - FLOOR) * l_in)).abs() < 0.02, "{tone:?} {v}: {l_in} -> {l_out}");
                // Dark shades stay dark: the image's darks don't turn into mid-tones.
                if l_in < 0.3 {
                    assert!(l_out < 0.35, "{tone:?} {v}: {l_out}");
                }
            }
            // Mid-tones are clearly the phosphor's colour.
            let mid = tone.apply_px([150; 3]);
            let m = oklab(mid);
            assert!(m[1].hypot(m[2]) > 0.08 && (hue(mid) - hue(p)).abs() < 0.15, "{tone:?}: {mid:?}");
        }
        assert_eq!(Tone::Color.apply_px([1, 2, 3]), [1, 2, 3]);
    }
}
