// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! The test families, in the order their sheets are painted. Most marks are white on a
//! black ground, the strongest contrast, so faint and soft edges still show. Colours
//! are the typed hex values throughout; each sheet's full-opacity marks and base
//! colours are the references its other marks are read against.

use super::grid::{self, Item};
use super::spec::{Brush, Settings, Shape, Sheet, ALL_BRUSHES};

const BLACK: [u8; 3] = [0, 0, 0];
const WHITE: [u8; 3] = [255, 255, 255];
const GREY: [u8; 3] = [128, 128, 128];
const OPACITIES: [f32; 8] = [0.05, 0.1, 0.2, 0.3, 0.45, 0.6, 0.8, 1.0];
const BLEND_BASES: [[u8; 3]; 12] = [
    BLACK,
    WHITE,
    GREY,
    [255, 0, 0],
    [0, 255, 0],
    [0, 0, 255],
    [255, 255, 0],
    [0, 255, 255],
    [255, 0, 255],
    [255, 128, 0],
    [46, 94, 46],
    [224, 176, 144],
];
const BLEND_OVERS: [[u8; 3]; 6] = [WHITE, BLACK, [255, 0, 0], [0, 255, 0], [0, 0, 255], GREY];

/// What the program needs to know about the sign and the brush.
pub struct Ctx {
    /// Canvas size on screen.
    pub w: i32,
    pub h: i32,
    /// The usual Spacing value.
    pub spacing: f32,
    /// SIZE to type for a brush radius in screen px (the profile's size mapping).
    pub size_for: Box<dyn Fn(f32) -> f32>,
}

impl Ctx {
    fn item(&self, family: &'static str, brush: Brush, r: f32, opacity: f32, color: [u8; 3], shape: Shape) -> Item {
        self.item_spaced(family, brush, r, opacity, self.spacing, color, shape)
    }

    #[allow(clippy::too_many_arguments)]
    fn item_spaced(&self, family: &'static str, brush: Brush, r: f32, opacity: f32, spacing: f32, color: [u8; 3], shape: Shape) -> Item {
        let set = Settings::new(brush, (self.size_for)(r), opacity, spacing, color);
        Item { family, cols: cols(family), ground: BLACK, under: None, set, shape, radius_px: r }
    }
}

/// Every sheet, in painting order.
pub fn program(ctx: &Ctx) -> Vec<Sheet> {
    let mut items = Vec::new();
    spots(ctx, &mut items);
    big_spots(ctx, &mut items);
    opacity(ctx, &mut items);
    blends(ctx, &mut items);
    textures(ctx, &mut items);
    random(ctx, &mut items);
    grid::pack(items, ctx.w, ctx.h, about)
}

/// Grid columns per sheet: fewer for bigger marks.
fn cols(family: &str) -> i32 {
    match family {
        "big-spots" => 4,
        "textures" => 9,
        _ => 12,
    }
}

pub fn about(family: &str) -> &'static str {
    match family {
        "spots" => "One click of every brush at six sizes, three times each: footprints, and whether textured brushes repeat.",
        "big-spots" => "Every brush at a large size: the texture in detail.",
        "opacity" => "Every brush at eight opacities, 1 to 5 passes, as spots, lines and back-and-forth drags.",
        "blends" => "Six colours over twelve base colours at four opacities: how colours mix.",
        "textures" => "Drags with soft and textured brushes at five spacings and three sizes.",
        "random" => "Random brush, size, opacity, colour, passes and base: a check for the fitted models.",
        _ => "",
    }
}

fn spots(ctx: &Ctx, out: &mut Vec<Item>) {
    let once = Shape::Spot { passes: 1 };
    for b in ALL_BRUSHES {
        for r in [3.0, 6.0, 10.0, 16.0, 24.0, 34.0] {
            out.extend((0..3).map(|_| ctx.item("spots", b, r, 1.0, WHITE, once)));
        }
    }
    for b in ALL_BRUSHES {
        for r in [16.0, 34.0] {
            out.push(ctx.item("spots", b, r, 1.0, GREY, once));
        }
    }
}

fn big_spots(ctx: &Ctx, out: &mut Vec<Item>) {
    let once = Shape::Spot { passes: 1 };
    for r in [100.0, 60.0] {
        out.extend(ALL_BRUSHES.map(|b| ctx.item("big-spots", b, r, 1.0, WHITE, once)));
    }
    out.extend([Brush::SplatterA, Brush::SplatterB].map(|b| ctx.item("big-spots", b, 100.0, 1.0, WHITE, once)));
}

fn opacity(ctx: &Ctx, out: &mut Vec<Item>) {
    let spot: fn(u32) -> Shape = |passes| Shape::Spot { passes };
    let line: fn(u32) -> Shape = |passes| Shape::Line { passes };
    for (r, shape) in [(16.0, spot), (10.0, line)] {
        for b in ALL_BRUSHES {
            for o in OPACITIES {
                out.extend((1..=5).map(|passes| ctx.item("opacity", b, r, o, WHITE, shape(passes))));
            }
        }
    }
    for b in ALL_BRUSHES {
        for o in [0.3, 1.0] {
            out.extend((2..=5).map(|passes| ctx.item("opacity", b, 10.0, o, WHITE, Shape::Zigzag { passes })));
        }
    }
}

fn blends(ctx: &Ctx, out: &mut Vec<Item>) {
    for half in BLEND_OVERS.chunks(3) {
        for base in BLEND_BASES {
            for &over in half {
                for o in [0.15, 0.35, 0.6, 1.0] {
                    let mut it = ctx.item("blends", Brush::Hard, 22.0, o, over, Shape::Spot { passes: 1 });
                    it.under = Some(base);
                    out.push(it);
                }
            }
        }
    }
}

fn textures(ctx: &Ctx, out: &mut Vec<Item>) {
    let line = Shape::Line { passes: 1 };
    for b in [Brush::Soft, Brush::Medium, Brush::Rough, Brush::SplatterA, Brush::SplatterB] {
        for spacing in [0.05, 0.25, 0.5, 1.0, 2.0] {
            out.extend([8.0, 16.0, 28.0].map(|r| ctx.item_spaced("textures", b, r, 1.0, spacing, WHITE, line)));
        }
    }
    for b in [Brush::Hard, Brush::Square] {
        out.extend([1.0, 2.0].map(|spacing| ctx.item_spaced("textures", b, 16.0, 1.0, spacing, WHITE, line)));
    }
}

fn random(ctx: &Ctx, out: &mut Vec<Item>) {
    let mut rng = Rng(0x5eed_0002);
    for _ in 0..288 {
        let brush = ALL_BRUSHES[rng.below(7)];
        let r = rng.range(4.0, 28.0).round();
        let opacity = rng.range(0.05, 1.0);
        let spacing = [0.1, 0.25, 0.5][rng.below(3)];
        let shape = match rng.below(3) {
            0 => Shape::Spot { passes: 1 + rng.below(3) as u32 },
            1 => Shape::Line { passes: 1 + rng.below(3) as u32 },
            _ => Shape::Zigzag { passes: 2 + rng.below(2) as u32 },
        };
        let under = rng.color();
        let mut it = ctx.item_spaced("random", brush, r, opacity, spacing, rng.color(), shape);
        it.under = Some(under);
        out.push(it);
    }
}

/// A small fixed-seed generator: the program must come out the same every time.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }

    fn range(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * (self.next() % 10_000) as f32 / 10_000.0
    }

    fn color(&mut self) -> [u8; 3] {
        let v = self.next();
        [v as u8, (v >> 8) as u8, (v >> 16) as u8]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ctx() -> Ctx {
        Ctx { w: 1035, h: 1038, spacing: 0.25, size_for: Box::new(|r| r / 0.84) }
    }

    #[test]
    fn the_program_is_the_same_every_time_and_fits() {
        let (a, b) = (program(&ctx()), program(&ctx()));
        assert_eq!(serde_json::to_string(&a).unwrap(), serde_json::to_string(&b).unwrap());
        let tests: usize = a.iter().map(|s| s.tests.len()).sum();
        let strokes: usize = a.iter().map(|s| s.strokes()).sum();
        assert!(a.len() <= 16 && tests > 1400 && strokes > 3000, "{} sheets, {tests} tests, {strokes} strokes", a.len());
        // Ids are unique and every mark is inside its cell.
        let mut ids: Vec<usize> = a.iter().flat_map(|s| s.tests.iter().map(|t| t.id)).collect();
        ids.dedup();
        assert_eq!(ids.len(), tests);
        for t in a.iter().flat_map(|s| &s.tests) {
            let [x, y, w, h] = t.cell;
            for p in t.strokes.iter().flatten() {
                assert!(p[0] > x && p[0] < x + w && p[1] > y && p[1] < y + h, "test {} {p:?} outside {:?}", t.id, t.cell);
            }
        }
    }
}
