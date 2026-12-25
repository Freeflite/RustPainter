// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! Turning the hue of a colour around the colour wheel (for "colour cycle"), keeping
//! its brightness and saturation, so a bright neon colour stays bright.

/// `rgb` (straight, not premultiplied, each 0..1) with its hue turned by `deg` degrees.
/// Greys have no hue and come back unchanged.
pub(crate) fn rotate(rgb: [f32; 3], deg: f32) -> [f32; 3] {
    let [r, g, b] = rgb;
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let chroma = max - min;
    if chroma <= 1e-6 || deg.rem_euclid(360.0) == 0.0 {
        return rgb;
    }
    let sector = if max == r {
        ((g - b) / chroma).rem_euclid(6.0)
    } else if max == g {
        (b - r) / chroma + 2.0
    } else {
        (r - g) / chroma + 4.0
    };
    let h = (sector * 60.0 + deg).rem_euclid(360.0) / 60.0;
    let x = chroma * (1.0 - (h.rem_euclid(2.0) - 1.0).abs());
    let (r1, g1, b1) = match h as u32 {
        0 => (chroma, x, 0.0),
        1 => (x, chroma, 0.0),
        2 => (0.0, chroma, x),
        3 => (0.0, x, chroma),
        4 => (x, 0.0, chroma),
        _ => (chroma, 0.0, x),
    };
    [r1 + min, g1 + min, b1 + min]
}

#[cfg(test)]
mod tests {
    use super::rotate;

    fn close(a: [f32; 3], b: [f32; 3]) -> bool {
        a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-4)
    }

    #[test]
    fn red_turns_to_green_then_blue_and_back() {
        assert!(close(rotate([1.0, 0.0, 0.0], 120.0), [0.0, 1.0, 0.0]));
        assert!(close(rotate([1.0, 0.0, 0.0], 240.0), [0.0, 0.0, 1.0]));
        assert!(close(rotate([1.0, 0.2, 0.1], 360.0), [1.0, 0.2, 0.1]));
        assert!(close(rotate(rotate([0.9, 0.5, 0.1], 100.0), 260.0), [0.9, 0.5, 0.1]));
    }

    #[test]
    fn greys_stay_grey() {
        assert_eq!(rotate([0.5, 0.5, 0.5], 90.0), [0.5, 0.5, 0.5]);
    }
}
