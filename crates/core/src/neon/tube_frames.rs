// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! Planning tubes frame by frame. The palette is found the usual way (on the grid, shared
//! by all frames); each full-size frame is then traced into tubes. Each later frame is
//! either painted fresh or copied from the frame before with only what's new painted
//! (`tube_copy`), whichever the estimate says is quicker.

use super::colors::boost;
use super::estimate::{default_timing, Clock};
use super::lit::lit_cells;
use super::order::order_strokes;
use super::pipeline::palette_and_style;
use super::sim::replay;
use super::tube_copy::additions;
use super::tubes::{trace_frame, Frame, Tubes};
use super::{fit, NeonBrushes, NeonCfg, NeonFrame, NeonPlan, NeonStep, NeonStyle, NeonTool};
use crate::color::{nearest, oklab, Lab};
use crate::geom::Pt;
use image::RgbaImage;

/// Stroke ends this close (cells) carry on as one drag.
const JOIN_CELLS: f32 = 1.0;

/// `frames` at the sign's shape, any size (bigger traces finer); a `w` x `h` grid.
pub(super) fn plan_tubes(frames: &[RgbaImage], w: usize, h: usize, brushes: &NeonBrushes, cfg: &NeonCfg) -> NeonPlan {
    let empty = |frames: Vec<NeonFrame>| NeonPlan { width: w, height: h, style: NeonStyle::Outline, frames };
    let Some(first) = frames.first() else { return empty(Vec::new()) };
    let aspect = first.width() as f32 / first.height().max(1) as f32;
    let grid: Vec<RgbaImage> = frames.iter().map(|f| fit::fit(f, w, h, aspect)).collect();
    let (palette, _) = palette_and_style(&grid, cfg);
    let labs: Vec<Lab> = palette.iter().map(|&c| oklab(c)).collect();
    let off = palette.len() as u16;
    let indexes: Vec<Vec<u16>> = frames
        .iter()
        .map(|img| {
            lit_cells(img)
                .cells
                .iter()
                .map(|c| match c {
                    Some(c) if !labs.is_empty() => nearest(&labs, oklab(if cfg.boost { boost(*c) } else { *c })) as u16,
                    _ => off,
                })
                .collect()
        })
        .collect();
    let trace = |k: usize, sizes: &[Option<usize>]| {
        let f = Frame { index: &indexes[k], w: frames[k].width() as usize, h: frames[k].height() as usize };
        trace_frame(&f, off, w, h, &brushes.radii, sizes)
    };
    // Every frame uses the brush sizes the fullest frame picks, so a line that stays put
    // is the same tube in every frame (and a copied frame needn't paint it again).
    let fullest = (0..frames.len()).max_by_key(|&k| indexes[k].iter().filter(|&&i| i != off).count()).unwrap_or(0);
    let mut sizes = vec![None; off as usize];
    for t in trace(fullest, &[]) {
        sizes[t.color] = Some(t.size);
    }
    let traced: Vec<Vec<Tubes>> = (0..frames.len()).map(|k| trace(k, &sizes)).collect();
    let (radii, timing) = (&brushes.radii, default_timing());
    let blank = vec![None; w * h];
    let mut pen: Pt = [w as f32 / 2.0, h as f32 / 2.0];
    let mut out: Vec<NeonFrame> = Vec::new();
    for (k, tubes) in traced.iter().enumerate() {
        let mut fresh_pen = pen;
        let steps = to_steps(tubes.clone(), &palette, &mut fresh_pen);
        let result = replay(&blank, w, h, &steps, radii);
        let mut pick = (NeonFrame { copy_previous: false, steps, result, missed: 0 }, fresh_pen);
        if let Some(prev) = out.last() {
            if let Some(a) = additions(&prev.result, tubes, &pick.0.result, &palette, w, h, radii) {
                let mut copy_pen = pen;
                let mut steps = to_steps(a.tubes, &palette, &mut copy_pen);
                if !a.erase.is_empty() {
                    steps.push(NeonStep { tool: NeonTool::Eraser, size: 0, color: [0; 3], strokes: a.erase });
                }
                let cost = |copy: bool, s: &[NeonStep]| Clock::new(&timing).frame(k, copy, s);
                if cost(true, &steps) < cost(false, &pick.0.steps) {
                    let result = replay(&prev.result, w, h, &steps, radii);
                    pick = (NeonFrame { copy_previous: true, steps, result, missed: 0 }, copy_pen);
                }
            }
        }
        pen = pick.1;
        out.push(pick.0);
    }
    empty(out)
}

/// One step per colour and size, strokes in drawing order.
fn to_steps(tubes: Vec<Tubes>, palette: &[[u8; 3]], pen: &mut Pt) -> Vec<NeonStep> {
    tubes
        .into_iter()
        .filter(|t| !t.strokes.is_empty())
        .map(|t| NeonStep { tool: NeonTool::Brush, size: t.size, color: palette[t.color], strokes: order_strokes(t.strokes, pen, JOIN_CELLS) })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;

    fn bars(n: usize) -> RgbaImage {
        // `n` thin vertical bars, left to right, on transparent.
        let mut img = RgbaImage::new(400, 200);
        for b in 0..n {
            for y in 40..160 {
                for x in 0..8 {
                    img.put_pixel(30 + b as u32 * 30 + x, y, Rgba([255, 40, 160, 255]));
                }
            }
        }
        img
    }

    const B: NeonBrushes = NeonBrushes { radii: [2.0, 2.7, 3.9, 5.8] };

    #[test]
    fn adding_lines_copies_and_paints_only_the_new_ones() {
        // One new bar beside eleven is cheaper to add to a copy than to paint all twelve.
        let plan = plan_tubes(&[bars(11), bars(12), bars(12)], 100, 50, &B, &NeonCfg::default());
        let strokes = |k: usize| plan.frames[k].steps.iter().map(|s| s.strokes.len()).sum::<usize>();
        assert_eq!(plan.style, NeonStyle::Outline);
        assert!(!plan.frames[0].copy_previous && strokes(0) == 11);
        assert!(plan.frames[1].copy_previous && strokes(1) == 1, "only the new bar");
        assert!(plan.frames[2].copy_previous && strokes(2) == 0, "nothing new");
        assert_eq!(plan.frames[1].result, plan.frames[2].result);
    }

    #[test]
    fn taking_lines_away_starts_fresh() {
        let plan = plan_tubes(&[bars(3), bars(1)], 100, 50, &B, &NeonCfg::default());
        assert!(!plan.frames[1].copy_previous);
        let lit = |k: usize| plan.frames[k].result.iter().filter(|c| c.is_some()).count();
        assert!(lit(1) * 2 < lit(0));
    }
}
