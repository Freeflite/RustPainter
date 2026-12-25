// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! Tests for text frames (word by word, typewriter) and for the preset suggestions.

use super::tests::{ink, pic};
use super::*;
use image::RgbaImage;

const WHITE: [u8; 3] = [255, 255, 255];

#[test]
fn word_by_word_cycles_words_at_one_scale() {
    let long = pic(40, 10, &[(0, 0, 40, 10, WHITE)]);
    let short = pic(20, 10, &[(0, 0, 20, 10, WHITE)]);
    let full = pic(64, 10, &[(0, 0, 40, 10, WHITE), (44, 0, 64, 10, WHITE)]);
    let f = text_frames(&full, &[long, short], Preset::WordByWord, 3, 40, 20);
    assert_eq!(f.len(), 3);
    assert_eq!(f[0], f[2]);
    // Both words drawn at the long word's scale, so the short one stays half as wide.
    let width = |i: &RgbaImage| (0..40).filter(|&x| (0..20).any(|y| i.get_pixel(x, y).0[3] > 0)).count();
    assert_eq!(width(&f[0]), 40);
    assert_eq!(width(&f[1]), 20);
}

#[test]
fn other_text_presets_animate_the_whole_text() {
    let full = pic(60, 20, &[(5, 5, 25, 15, WHITE), (35, 5, 55, 15, WHITE)]);
    let word = pic(20, 10, &[(0, 0, 20, 10, WHITE)]);
    for p in [Preset::Typewriter, Preset::ScrollLeft, Preset::Flicker] {
        assert_eq!(text_frames(&full, std::slice::from_ref(&word), p, 5, 60, 20), frames(&full, p, 5, 60, 20), "{}", p.name());
    }
    assert_eq!(text_frames(&full, &[], Preset::WordByWord, 3, 60, 20), frames(&full, Preset::Still, 3, 60, 20));
}

fn disc(size: u32, inner: f32) -> RgbaImage {
    let mut img = RgbaImage::new(size, size);
    let c = size as f32 / 2.0;
    for (x, y, p) in img.enumerate_pixels_mut() {
        let d = (x as f32 + 0.5 - c).hypot(y as f32 + 0.5 - c);
        if d <= c - 1.0 && d >= inner {
            p.0 = [255, 60, 200, 255];
        }
    }
    img
}

#[test]
fn suggestions_suit_the_picture() {
    let cheapest_first = |v: &[Preset]| v.windows(2).all(|w| w[0].relative_cost(5) <= w[1].relative_cost(5));
    let text = suggest(&pic(80, 20, &[(0, 0, 80, 20, WHITE)]), true);
    assert_eq!(text, vec![Preset::Typewriter, Preset::WordByWord, Preset::Flicker, Preset::ScrollLeft]);

    let round = suggest(&disc(100, 0.0), false);
    assert!(round.contains(&Preset::Spin) && round.contains(&Preset::Pulse), "{round:?}");
    let wide = suggest(&pic(220, 70, &[(10, 10, 210, 60, WHITE)]), false);
    assert!(wide.contains(&Preset::Flip), "{wide:?}");
    let ring = suggest(&disc(200, 96.0), false);
    assert_eq!(ring[0], Preset::DrawOn, "{ring:?}");
    assert!(ring.contains(&Preset::Flicker) && ring.contains(&Preset::Spin), "{ring:?}");

    // An opaque picture: a red square on a white background.
    let mut on_white = pic(90, 90, &[(30, 30, 60, 60, [255, 0, 0])]);
    for p in on_white.pixels_mut().filter(|p| p.0[3] == 0) {
        p.0 = [255, 255, 255, 255];
    }
    let opaque = suggest(&on_white, false);
    let empty = suggest(&RgbaImage::new(10, 10), false);
    for v in [&text, &round, &wide, &ring, &opaque, &empty] {
        assert!((3..=4).contains(&v.len()) && cheapest_first(v), "{v:?}");
    }
    for v in [&round, &wide, &ring, &opaque, &empty] {
        assert!(v.iter().all(|p| !p.text_only()), "{v:?}");
    }
    assert!(!opaque.contains(&Preset::Spin) && !opaque.contains(&Preset::DrawOn), "{opaque:?}");
}

#[test]
fn ink_helper_counts_alpha() {
    assert_eq!(ink(&pic(4, 4, &[(0, 0, 2, 4, WHITE)]), 0, 4), 8.0);
}
