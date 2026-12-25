// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! Checking a painted frame against its plan, from a screenshot of the sign. Neon paints
//! in seconds, so after each frame RustPainter looks at what's lit: a cell well inside a
//! planned tube that didn't light up is a gap (painted again), and a lit patch well away
//! from every tube is a stray mark (erased).

use super::sign::Grid;
use image::RgbImage;
use rustpainter_core::neon::{NeonStep, NeonTool};

/// A pixel with a channel at least this bright is lit (the bare mesh stays under ~170;
/// neon colours are pushed to full brightness).
const LIT: u8 = 200;

/// What the screenshot shows against the plan, per grid cell.
pub struct Seen {
    /// Planned lit, well inside a tube, but dark on screen.
    pub missing: Vec<bool>,
    /// Lit on screen, but well away from every planned tube.
    pub stray: Vec<bool>,
}

impl Seen {
    pub fn counts(&self) -> (usize, usize) {
        (self.missing.iter().filter(|&&m| m).count(), self.stray.iter().filter(|&&s| s).count())
    }
}

/// Lit cells in `shot` (a capture of the sign's mesh box), sampled at each cell's centre.
pub fn lit_cells(shot: &RgbImage, g: &Grid) -> Vec<bool> {
    let (sx, sy) = (shot.width() as f32 / g.w as f32, shot.height() as f32 / g.h as f32);
    (0..g.w * g.h)
        .map(|i| {
            let x = (((i % g.w) as f32 + 0.5) * sx) as u32;
            let y = (((i / g.w) as f32 + 0.5) * sy) as u32;
            let p = shot.get_pixel(x.min(shot.width() - 1), y.min(shot.height() - 1)).0;
            p.into_iter().max().unwrap_or(0) >= LIT
        })
        .collect()
}

/// Compares what's lit with the planned `result` (lit colour per cell).
pub fn compare(lit: &[bool], result: &[Option<[u8; 3]>], g: &Grid) -> Seen {
    let planned: Vec<bool> = result.iter().map(Option::is_some).collect();
    // Tube edges and glow make the boundary fuzzy: judge only clear cases.
    let inside = grow(&planned, g, -1);
    let near = grow(&planned, g, g.brushes.radii[0].ceil() as i32 + 1);
    Seen {
        missing: (0..lit.len()).map(|i| inside[i] && !lit[i]).collect(),
        stray: (0..lit.len()).map(|i| lit[i] && !near[i]).collect(),
    }
}

/// `cells` grown by `by` cells (shrunk when negative), in chessboard distance.
fn grow(cells: &[bool], g: &Grid, by: i32) -> Vec<bool> {
    let (w, h) = (g.w as i32, g.h as i32);
    let r = by.abs();
    (0..cells.len())
        .map(|i| {
            let (x, y) = ((i % g.w) as i32, (i / g.w) as i32);
            let mut around = (-r..=r).flat_map(|dy| (-r..=r).map(move |dx| (x + dx, y + dy)));
            let at = |(nx, ny): (i32, i32)| nx >= 0 && ny >= 0 && nx < w && ny < h && cells[(ny * w + nx) as usize];
            if by >= 0 { around.any(at) } else { around.all(at) }
        })
        .collect()
}

/// Dabs that fix what `seen` found: the smallest brush in the planned colour on gaps,
/// the smallest eraser on stray marks. Each dab covers its neighbours, so they're spread
/// out.
pub fn fixes(seen: &Seen, result: &[Option<[u8; 3]>], g: &Grid) -> Vec<NeonStep> {
    let r = g.brushes.radii[0];
    let spread = |marked: &[bool]| -> Vec<usize> {
        let mut left = marked.to_vec();
        let mut picks = Vec::new();
        for i in 0..left.len() {
            if !left[i] {
                continue;
            }
            picks.push(i);
            let (x, y) = ((i % g.w) as f32, (i / g.w) as f32);
            for (j, l) in left.iter_mut().enumerate() {
                let (dx, dy) = ((j % g.w) as f32 - x, (j / g.w) as f32 - y);
                if dx * dx + dy * dy <= r * r {
                    *l = false;
                }
            }
        }
        picks
    };
    let at = |i: usize| vec![[(i % g.w) as f32, (i / g.w) as f32]];
    let mut steps: Vec<NeonStep> = Vec::new();
    for i in spread(&seen.missing) {
        let Some(color) = result[i] else { continue };
        match steps.iter_mut().find(|s| s.tool == NeonTool::Brush && s.color == color) {
            Some(s) => s.strokes.push(at(i)),
            None => steps.push(NeonStep { tool: NeonTool::Brush, size: 0, color, strokes: vec![at(i)] }),
        }
    }
    let erase: Vec<Vec<[f32; 2]>> = spread(&seen.stray).into_iter().map(at).collect();
    if !erase.is_empty() {
        steps.push(NeonStep { tool: NeonTool::Eraser, size: 0, color: [0; 3], strokes: erase });
    }
    steps
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::rect::ScreenRect;
    use rustpainter_core::neon::NeonBrushes;

    fn grid() -> Grid {
        let mesh = ScreenRect { x: 0, y: 0, w: 400, h: 200 };
        Grid { mesh, w: 100, h: 50, cell: 4.0, stretch: 1.0, brushes: NeonBrushes { radii: [2.0, 2.7, 3.9, 5.8] }, offset: [0.0; 2] }
    }

    #[test]
    fn finds_a_gap_in_a_tube_and_a_stray_mark() {
        let g = grid();
        // Planned: a bar 5 cells tall across the middle.
        let result: Vec<Option<[u8; 3]>> = (0..g.w * g.h).map(|i| ((23..28).contains(&(i / g.w))).then_some([0, 255, 0])).collect();
        // Painted: the bar with a gap at x 40..50, plus a stray blob at (80, 5).
        let shot = RgbImage::from_fn(400, 200, |x, y| {
            let (cx, cy) = (x / 4, y / 4);
            let bar = (23..28).contains(&cy) && !(40..50).contains(&cx);
            let stray = (78..82).contains(&cx) && (3..7).contains(&cy);
            if bar || stray { image::Rgb([30, 250, 40]) } else { image::Rgb([60, 60, 60]) }
        });
        let seen = compare(&lit_cells(&shot, &g), &result, &g);
        let (missing, stray) = seen.counts();
        assert!(missing > 0 && missing <= 30, "{missing}");
        assert_eq!(stray, 16);
        let steps = fixes(&seen, &result, &g);
        assert!(steps.iter().any(|s| s.tool == NeonTool::Brush && s.color == [0, 255, 0]));
        let erase = steps.iter().find(|s| s.tool == NeonTool::Eraser).expect("erases the stray mark");
        assert!(erase.strokes.len() <= 4);
    }

    #[test]
    fn a_good_paint_needs_nothing() {
        let g = grid();
        let result: Vec<Option<[u8; 3]>> = (0..g.w * g.h).map(|i| ((23..28).contains(&(i / g.w))).then_some([0, 255, 0])).collect();
        // Glow spills a cell past the tube: not a stray mark.
        let shot = RgbImage::from_fn(400, 200, |_, y| if (22..29).contains(&(y / 4)) { image::Rgb([30, 250, 40]) } else { image::Rgb([60, 60, 60]) });
        let seen = compare(&lit_cells(&shot, &g), &result, &g);
        assert_eq!(seen.counts(), (0, 0));
        assert!(fixes(&seen, &result, &g).is_empty());
    }
}
