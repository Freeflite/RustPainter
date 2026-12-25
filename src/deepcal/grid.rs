// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! Lays tests out in a grid of square cells over the canvas and packs them into sheets.

use super::spec::{Settings, Shape, Sheet, Test};

/// Kept clear along the canvas edge.
const MARGIN: i32 = 6;
/// Kept clear between a mark and its cell's edge.
const PAD: f32 = 6.0;

/// One test before it has a place: what to paint, on what, in how dense a grid.
pub struct Item {
    pub family: &'static str,
    pub cols: i32,
    pub ground: [u8; 3],
    pub under: Option<[u8; 3]>,
    pub set: Settings,
    pub shape: Shape,
    pub radius_px: f32,
}

/// Cell size for a grid of `cols` columns on a canvas `w` px wide.
pub fn cell_size(w: i32, cols: i32) -> i32 {
    (w - 2 * MARGIN) / cols
}

/// The cells of a grid with `cols` columns over a `w` x `h` px canvas, row by row.
pub fn cells(w: i32, h: i32, cols: i32) -> Vec<[i32; 4]> {
    let size = cell_size(w, cols);
    let rows = (h - 2 * MARGIN) / size;
    (0..rows).flat_map(|r| (0..cols).map(move |c| [MARGIN + c * size, MARGIN + r * size, size, size])).collect()
}

/// The drags that make `shape` in `cell` with a brush of radius `r`. Lines run
/// across the cell's middle, as long as the brush leaves room for.
pub fn strokes(cell: [i32; 4], shape: Shape, r: f32) -> Vec<Vec<[i32; 2]>> {
    let (cx, cy) = (cell[0] + cell[2] / 2, cell[1] + cell[3] / 2);
    let half = (cell[2] as f32 / 2.0 - r - PAD).max(2.0) as i32;
    let (a, b) = ([cx - half, cy], [cx + half, cy]);
    match shape {
        Shape::Spot { passes } => vec![vec![[cx, cy]]; passes as usize],
        Shape::Line { passes } => vec![vec![a, b]; passes as usize],
        Shape::Zigzag { passes } => vec![(0..=passes).map(|k| if k % 2 == 0 { a } else { b }).collect()],
    }
}

/// Packs items into sheets in order. Each family starts a new sheet, and so does a
/// different grid or ground. `about` describes a family.
pub fn pack(items: Vec<Item>, w: i32, h: i32, about: impl Fn(&str) -> &'static str) -> Vec<Sheet> {
    let mut sheets: Vec<Sheet> = Vec::new();
    let mut free: Vec<[i32; 4]> = Vec::new();
    let mut last: Option<(&str, i32, [u8; 3])> = None;
    for (id, it) in items.into_iter().enumerate() {
        if last != Some((it.family, it.cols, it.ground)) || free.is_empty() {
            free = cells(w, h, it.cols);
            free.reverse();
            last = Some((it.family, it.cols, it.ground));
            sheets.push(Sheet { name: String::new(), about: String::new(), ground: it.ground, tests: Vec::new() });
        }
        let sheet = sheets.last_mut().expect("a sheet was just added");
        let cell = free.pop().expect("a fresh grid has cells");
        if sheet.name.is_empty() {
            sheet.name = it.family.to_string();
            sheet.about = about(it.family).to_string();
        }
        let strokes = strokes(cell, it.shape, it.radius_px);
        sheet.tests.push(Test { id, family: it.family.to_string(), cell, under: it.under, set: it.set, shape: it.shape, radius_px: it.radius_px, strokes });
    }
    sheets
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::deepcal::spec::Brush;

    #[test]
    fn cells_tile_the_canvas_without_overlap() {
        let c = cells(1035, 1038, 12);
        assert_eq!(c.len(), 144);
        assert!(c.iter().all(|r| r[0] >= MARGIN && r[1] >= MARGIN && r[0] + r[2] <= 1035 - MARGIN + 1 && r[1] + r[3] <= 1038));
        assert_eq!(c[1][0] - c[0][0], c[0][2]);
    }

    #[test]
    fn marks_stay_inside_their_cell() {
        let cell = [10, 20, 85, 85];
        for shape in [Shape::Spot { passes: 2 }, Shape::Line { passes: 3 }, Shape::Zigzag { passes: 4 }] {
            for r in [3.0, 16.0, 30.0] {
                let s = strokes(cell, shape, r);
                assert_eq!(s.len(), if matches!(shape, Shape::Zigzag { .. }) { 1 } else { shape.passes() as usize });
                for p in s.iter().flatten() {
                    assert!(p[0] as f32 - r >= 10.0 && p[0] as f32 + r <= 95.0, "{shape:?} r {r}: {p:?}");
                }
            }
        }
        assert_eq!(strokes(cell, Shape::Zigzag { passes: 3 }, 8.0)[0].len(), 4);
    }

    #[test]
    fn a_new_grid_or_ground_starts_a_new_sheet() {
        let item = |cols, ground| Item {
            family: if cols == 12 { "small" } else { "big" },
            cols,
            ground,
            under: None,
            set: Settings::new(Brush::Hard, 10.0, 1.0, 0.25, [255; 3]),
            shape: Shape::Spot { passes: 1 },
            radius_px: 8.0,
        };
        let mut items: Vec<Item> = (0..150).map(|_| item(12, [0; 3])).collect();
        items.push(item(4, [0; 3]));
        items.push(item(12, [9; 3]));
        items.push(item(12, [9; 3]));
        let sheets = pack(items, 1035, 1038, |_| "about");
        let sizes: Vec<usize> = sheets.iter().map(|s| s.tests.len()).collect();
        assert_eq!(sizes, vec![144, 6, 1, 2]);
        assert_eq!(sheets[3].ground, [9; 3]);
        assert_eq!((sheets[2].name.as_str(), sheets[3].name.as_str()), ("big", "small"));
        assert_eq!(sheets[0].tests[143].id, 143);
    }
}
