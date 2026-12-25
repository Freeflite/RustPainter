// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! Does the colour preview swatch show the colour we typed? (Used by calibration; the
//! painter trusts the typed hex and only logs this.)
//!
//! Screenshots don't show the swatch faithfully, most likely because of Windows HDR:
//! colours come out about twice as bright and bright ones max out (typed #B0DE23 reads
//! as #FFFF00). What survives is the hue, and it's never darker than the real colour.
//! That's enough to catch typing that went wrong (a different hue) or didn't take (the
//! previous, usually darker, colour).

use rustpainter_core::color::hsv;

const TOLERANCE: u8 = 24;
const MAX_HUE_DIFF: f32 = 30.0;

pub fn matches(got: [u8; 3], want: [u8; 3], gamma: f32) -> bool {
    let shown = |v: u8| (255.0 * (v as f32 / 255.0).powf(gamma)).round() as u8;
    let near = |a: [u8; 3], b: [u8; 3]| (0..3).all(|k| a[k].abs_diff(b[k]) <= TOLERANCE);
    near(got, want) || near(got, want.map(shown)) || same_hue_not_darker(got, want)
}

fn same_hue_not_darker(got: [u8; 3], want: [u8; 3]) -> bool {
    let (hw, sw, vw) = hsv(want);
    let (hg, sg, vg) = hsv(got);
    if vg + 0.1 < vw {
        return false;
    }
    if sw >= 0.2 && vw >= 0.06 {
        let d = (hw - hg).abs() % 360.0;
        d.min(360.0 - d) <= MAX_HUE_DIFF
    } else {
        // Greys and near-black have no reliable hue: compare saturation instead.
        (sg - sw).abs() <= 0.35
    }
}

#[cfg(test)]
mod tests {
    use super::matches;

    const G: f32 = 0.68;

    #[test]
    fn accepts_what_the_game_showed() {
        // Typed colour -> what the swatch showed, measured in game.
        for (want, got) in [
            ([0x0A, 0x0D, 0x06], [0x1C, 0x21, 0x13]),
            ([0x1D, 0x26, 0x11], [0x3C, 0x4B, 0x27]),
            ([0x2F, 0x44, 0x20], [0x5B, 0x7F, 0x41]),
            ([0xB0, 0xDE, 0x23], [0xFF, 0xFF, 0x00]),
            ([0xE9, 0x0E, 0x41], [0xFF, 0x00, 0x72]),
            ([0xFF, 0x00, 0xFF], [0xFF, 0x00, 0xFF]),
            ([0, 0, 0], [0, 0, 0]),
        ] {
            assert!(matches(got, want, G), "{want:02X?} shown as {got:02X?}");
        }
    }

    #[test]
    fn catches_wrong_or_missing_colours() {
        // "0C1007" typed with the first character moved to the end gives C10070.
        assert!(!matches([0xC1, 0x00, 0x70], [0x0C, 0x10, 0x07], G));
        // Typing didn't take: the swatch still shows the previous, darker colour.
        assert!(!matches([0x3C, 0x4B, 0x27], [0xAE, 0xDB, 0x22], G));
        // Orange typed, green shown.
        assert!(!matches([0x5B, 0x7F, 0x41], [0xA5, 0x4A, 0x0B], G));
    }
}
