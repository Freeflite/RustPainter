// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! Splits the palette into the background, dim glow colours and bright line colours.

use crate::color::{oklab, Rgb};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Classes {
    /// The largest colour (the planner paints it first on an unpainted canvas).
    pub background: usize,
    /// Dim halo colours, painted as soft glows instead of flat patches.
    pub glow: Vec<usize>,
    /// Bright colours, painted crisp with the hard brush.
    pub lines: Vec<usize>,
}

/// Colours used in `target` whose Oklab L is within `dim_lightness` of the background's
/// are glow colours; the rest are line colours.
pub fn classify(palette: &[Rgb], target: &[u16], dim_lightness: f32) -> Classes {
    let mut need = vec![0usize; palette.len()];
    for &t in target {
        need[t as usize] += 1;
    }
    // First of the largest, as the planner orders them.
    let background = (0..palette.len()).fold(0, |b, c| if need[c] > need[b] { c } else { b });
    let lb = oklab(palette[background])[0];
    let (mut glow, mut lines) = (Vec::new(), Vec::new());
    for c in (0..palette.len()).filter(|&c| c != background && need[c] > 0) {
        if (oklab(palette[c])[0] - lb).abs() <= dim_lightness {
            glow.push(c);
        } else {
            lines.push(c);
        }
    }
    Classes { background, glow, lines }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn synthetic_neon_palette() {
        // black bg, dim olive halo, dark teal halo, bright yellow-green, orange, cyan, unused white
        let pal: Vec<Rgb> = vec![
            [0xB6, 0xE3, 0x31],
            [0x05, 0x06, 0x03],
            [0x1E, 0x23, 0x12],
            [0x10, 0x30, 0x30],
            [0xB8, 0x55, 0x0F],
            [0x21, 0xAE, 0xA9],
            [0xFF, 0xFF, 0xFF],
        ];
        let counts = [30, 500, 200, 40, 20, 20, 0];
        let target: Vec<u16> = counts.iter().enumerate().flat_map(|(c, &n)| std::iter::repeat_n(c as u16, n)).collect();
        let k = classify(&pal, &target, 0.35);
        assert_eq!(k.background, 1);
        assert_eq!(k.glow, vec![2, 3]);
        assert_eq!(k.lines, vec![0, 4, 5]);
        // A tighter threshold keeps the teal as a line colour.
        assert_eq!(classify(&pal, &target, 0.15).glow, vec![2]);
        // On white, the colours near white in lightness are the glow colours.
        let mut t2 = target.clone();
        t2.extend(std::iter::repeat_n(6, 600));
        let k2 = classify(&pal, &t2, 0.35);
        assert_eq!(k2.background, 6);
        assert_eq!(k2.glow, vec![0, 5]);
        assert_eq!(k2.lines, vec![1, 2, 3, 4]);
    }
}
