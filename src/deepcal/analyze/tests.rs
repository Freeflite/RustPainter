// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! The analysis on made-up sheets: the real program painted by a stand-in game whose
//! brushes, mixing and screen are known, so every number the analysis reports can be
//! checked against the truth.

use super::*;
use crate::deepcal::families::{self, Ctx};
use crate::deepcal::spec::{Brush, Sheet, Test};
use crate::deepcal::store::SheetLog;
use image::{Rgb, RgbImage};

const W: i32 = 1035;
const H: i32 = 1038;
/// The stand-in game draws every mark this far right of the click.
const OFF_X: f32 = 1.0;

/// The stand-in screen: brightens, like HDR does.
fn screen(t: f32) -> u8 {
    ((t.clamp(0.0, 1.0).powf(0.8) * 0.94 + 0.05) * 255.0).round() as u8
}

struct Paint {
    p: Vec<[f32; 3]>,
    /// The stroke being painted: each pixel's strongest dab so far (as in the game, the
    /// dabs of one drag don't add up), and the pixels it touched.
    mask: Vec<f32>,
    touched: Vec<usize>,
}

impl Paint {
    fn new(c: [u8; 3]) -> Self {
        Self { p: vec![c.map(|v| v as f32 / 255.0); (W * H) as usize], mask: vec![0.0; (W * H) as usize], touched: Vec::new() }
    }

    fn fill(&mut self, r: [i32; 4], c: [u8; 3]) {
        for y in r[1] + 1..r[1] + r[3] - 1 {
            for x in r[0] + 1..r[0] + r[2] - 1 {
                self.p[(y * W + x) as usize] = c.map(|v| v as f32 / 255.0);
            }
        }
    }

    /// One dab into the stroke's mask. Textured brushes cover a random half.
    fn dab(&mut self, cx: f32, cy: f32, t: &Test, seed: u64) {
        let r = t.radius_px;
        let reach = r.ceil() as i32 + 1;
        for y in (cy as i32 - reach).max(0)..(cy as i32 + reach).min(H) {
            for x in (cx as i32 - reach).max(0)..(cx as i32 + reach).min(W) {
                let (dx, dy) = (x as f32 - cx, y as f32 - cy);
                let q = (dx * dx + dy * dy) / (r * r);
                let shape = match t.set.brush {
                    Brush::Square if dx.abs() < r && dy.abs() < r => 1.0,
                    Brush::Soft if q < 1.0 => (1.0 - q).powi(2),
                    Brush::Hard | Brush::Medium if q < 1.0 => 1.0,
                    Brush::Rough | Brush::SplatterA | Brush::SplatterB if q < 1.0 && noise(x, y, seed) => 1.0,
                    _ => 0.0,
                };
                let (a, i) = (t.set.opacity * shape, (y * W + x) as usize);
                if a > self.mask[i] {
                    if self.mask[i] == 0.0 {
                        self.touched.push(i);
                    }
                    self.mask[i] = a;
                }
            }
        }
    }

    /// One stroke: its dabs, then the colour mixed in once on the typed values.
    fn stroke(&mut self, t: &Test, k: usize) {
        self.dabs(t, k);
        let c = t.set.color.map(|v| v as f32 / 255.0);
        for i in std::mem::take(&mut self.touched) {
            let (a, px) = (std::mem::take(&mut self.mask[i]), &mut self.p[i]);
            (0..3).for_each(|k| px[k] += a * (c[k] - px[k]));
        }
    }

    fn dabs(&mut self, t: &Test, k: usize) {
        let pts = &t.strokes[k];
        let seed = (t.id * 8 + k) as u64;
        let at = |p: [i32; 2]| (p[0] as f32 + OFF_X, p[1] as f32);
        if pts.len() == 1 {
            let (x, y) = at(pts[0]);
            return self.dab(x, y, t, seed);
        }
        let step = (t.set.spacing * t.radius_px).max(1.0);
        for (i, w) in pts.windows(2).enumerate() {
            let ((ax, ay), (bx, by)) = (at(w[0]), at(w[1]));
            let n = ((bx - ax).hypot(by - ay) / step).ceil().max(1.0) as usize;
            for j in usize::from(i > 0)..=n {
                let f = j as f32 / n as f32;
                self.dab(ax + f * (bx - ax), ay + f * (by - ay), t, seed + j as u64 * 131);
            }
        }
    }

    fn shot(&self) -> RgbImage {
        RgbImage::from_fn(W as u32, H as u32, |x, y| Rgb(self.p[(y as i32 * W + x as i32) as usize].map(screen)))
    }
}

fn noise(x: i32, y: i32, seed: u64) -> bool {
    let mut v = (x as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ (y as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F) ^ seed.wrapping_mul(0x1656_67B1_9E37_79F9);
    v ^= v >> 29;
    v = v.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    v ^= v >> 32;
    v.is_multiple_of(2)
}

/// Paints `sheet` with the stand-in game and saves it as the capture would.
fn capture(store: &Store, i: usize, sheet: &Sheet) {
    let dir = store.sheet_dir(i, sheet);
    fs::create_dir_all(&dir).unwrap();
    let mut p = Paint::new(sheet.ground);
    p.shot().save(dir.join("ground.png")).unwrap();
    let (bases, tests) = crate::deepcal::capture::order(sheet);
    for t in &bases {
        p.fill(t.cell, t.under.unwrap());
    }
    if !bases.is_empty() {
        p.shot().save(dir.join("bases.png")).unwrap();
    }
    for t in tests {
        (0..t.strokes.len()).for_each(|k| p.stroke(t, k));
    }
    p.shot().save(dir.join("after.png")).unwrap();
    let log = SheetLog { seconds: 1.0, actions: vec![("color".into(), 0.9), ("stroke:1".into(), 0.1), ("stroke:2".into(), 0.15)] };
    store.save_log(i, sheet, &log).unwrap();
}

#[test]
fn finds_what_the_stand_in_game_does() {
    let dir = std::env::temp_dir().join(format!("rp-deepcal-analysis-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let store = Store::new(&dir);
    let ctx = Ctx { w: W, h: H, spacing: 0.25, size_for: Box::new(|r| r / 0.84) };
    let program = store.program([W, H], || families::program(&ctx)).unwrap();
    // One sheet of each family, and every opacity sheet (the check needs them all).
    let mut seen = Vec::new();
    for (i, s) in program.iter().enumerate() {
        if !seen.contains(&s.name) || s.name == "opacity" {
            seen.push(s.name.clone());
            capture(&store, i, s);
        }
    }
    let m = run(&store, &program, &dir.join("analysis")).unwrap();
    let report = fs::read_to_string(dir.join("analysis").join("report.txt")).unwrap();
    let _ = fs::remove_dir_all(&dir);

    assert_eq!(m.sheets.len(), 10, "{:?}", m.sheets);
    assert!(m.screen.fit_miss[0] < 1.5, "screen fit {:?}", m.screen.fit_miss);
    assert!((m.mark_offset[0] - OFF_X).abs() <= 0.5 && m.mark_offset[1].abs() <= 0.5, "offset {:?}", m.mark_offset);
    // Mixing: on the typed values, coverage = opacity.
    assert_eq!(m.blends.space, Space::Typed, "{report}");
    for r in &m.blends.rows {
        assert!((r.alpha[0] - r.opacity).abs() < 0.03 && r.miss[0] < 3.0, "{r:?}");
    }
    // Footprints: hard discs and soft (1 - q)^2 domes at the expected size.
    let print = |b: Brush, r: f32| m.footprints.iter().find(|f| f.brush == b && f.radius_px == r && f.color == [255; 3]).unwrap();
    for r in [10.0, 16.0, 34.0] {
        let hard = print(Brush::Hard, r);
        assert!((hard.r_ratio - 1.0).abs() < 0.08 && hard.falloff <= 0.1 && (hard.peak - 1.0).abs() < 0.05, "{hard:?}");
        assert!(hard.repeat.unwrap() < 0.1 && hard.halo < 0.05, "{hard:?}");
        let soft = print(Brush::Soft, r);
        assert!((soft.r_ratio - 1.0).abs() < 0.1 && (1.5..=2.5).contains(&soft.falloff), "{soft:?}");
    }
    let rough = print(Brush::Rough, 16.0);
    assert!(rough.repeat.unwrap() > 0.3 && (rough.area_ratio - 0.5).abs() < 0.1, "{rough:?}");
    // Passes: one pass leaves the opacity, and repeats build up.
    let hard = m.passes.iter().find(|p| p.brush == Brush::Hard && p.kind == "spot").unwrap();
    for (o, a) in hard.opacities.iter().zip(&hard.alpha) {
        assert!((a[0].unwrap() - o).abs() < 0.03, "{o}: {a:?}");
    }
    assert!(hard.stack_miss.unwrap() < 0.03 && hard.stack_miss < hard.same_miss, "{hard:?}");
    // Going back and forth within one drag adds nothing.
    let zig = m.passes.iter().find(|p| p.brush == Brush::Hard && p.kind == "zigzag").unwrap();
    assert!(zig.same_miss.unwrap() < zig.stack_miss.unwrap(), "{zig:?}");
    // Textured drags and the random check come out, and the check is predicted well.
    assert!(!m.strokes.is_empty());
    let check = m.check.as_ref().unwrap();
    assert!(check.tests > 100 && check.color_miss[0] < 6.0, "{check:?}");
    assert!(m.timing.iter().any(|t| t.what == "color"));
    assert!(report.contains("FOOTPRINTS") && report.contains("CHECK"), "{report}");
}
