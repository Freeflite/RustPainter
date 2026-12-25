// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! Measures a neon sign: paints one white dab of each brush size on frame 1, reads how
//! wide and tall each comes out and where it lands, then erases them. Signs differ in
//! texture size and shape, so this is what makes plans fit the sign.

use super::controls::NeonControls;
use super::sign::NeonSetup;
use crate::calib::probe::Probe;
use crate::game::driver::Driver;
use crate::game::rect::ScreenRect;
use crate::paint::draw_stroke;
use anyhow::{bail, Result};
use image::RgbImage;
use rustpainter_core::neon::NeonTool;
use rustpainter_core::profile::Profile;

/// Where the 4 test dabs go, as fractions of the mesh: a row near the top left, clear of
/// the posts in the middle.
const SPOTS: [(f32, f32); 4] = [(0.08, 0.2), (0.16, 0.2), (0.25, 0.2), (0.35, 0.2)];
/// A lit dab's core is at least this bright (the bare mesh stays under about 170).
const LIT: u8 = 235;
/// How far from where it was clicked a dab's core may be found, screen px.
const SEARCH: i32 = 40;

/// One measured dab.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Dab {
    pub w: f32,
    pub h: f32,
    /// Centre minus where it was clicked.
    pub off: [f32; 2],
}

fn lum(img: &RgbImage, x: i32, y: i32) -> u8 {
    let p = img.get_pixel(x as u32, y as u32).0;
    ((p[0] as u16 + p[1] as u16 + p[2] as u16) / 3) as u8
}

/// The lit dab nearest `at` (image coordinates) that wasn't lit in `before`.
pub fn find_dab(before: &RgbImage, after: &RgbImage, at: (i32, i32)) -> Option<Dab> {
    let (w, h) = (after.width() as i32, after.height() as i32);
    let new_lit = |x: i32, y: i32| x >= 0 && y >= 0 && x < w && y < h && lum(after, x, y) >= LIT && lum(before, x, y) < LIT;
    let seed = (-SEARCH..=SEARCH)
        .flat_map(|dy| (-SEARCH..=SEARCH).map(move |dx| (dx, dy)))
        .filter(|&(dx, dy)| new_lit(at.0 + dx, at.1 + dy))
        .min_by_key(|&(dx, dy)| dx * dx + dy * dy)?;
    let mut seen = vec![false; (w * h) as usize];
    let mut todo = vec![(at.0 + seed.0, at.1 + seed.1)];
    let (mut n, mut sx, mut sy) = (0usize, 0i64, 0i64);
    let (mut x0, mut x1, mut y0, mut y1) = (i32::MAX, i32::MIN, i32::MAX, i32::MIN);
    while let Some((x, y)) = todo.pop() {
        if !new_lit(x, y) || std::mem::replace(&mut seen[(y * w + x) as usize], true) {
            continue;
        }
        n += 1;
        (sx, sy) = (sx + x as i64, sy + y as i64);
        (x0, x1, y0, y1) = (x0.min(x), x1.max(x), y0.min(y), y1.max(y));
        todo.extend([(x + 1, y), (x - 1, y), (x, y + 1), (x, y - 1)]);
    }
    let c = [sx as f32 / n as f32, sy as f32 / n as f32];
    (n >= 12).then(|| Dab { w: (x1 - x0 + 1) as f32, h: (y1 - y0 + 1) as f32, off: [c[0] - at.0 as f32, c[1] - at.1 as f32] })
}

/// Dab widths, stretch (height / width) and landing offset from the 4 dabs, if they make
/// sense (each size bigger than the last, a believable stretch).
pub fn conclude(dabs: &[Dab; 4]) -> Option<([f32; 4], f32, [f32; 2])> {
    let widths = dabs.map(|d| d.w);
    if widths.windows(2).any(|p| p[1] <= p[0]) {
        return None;
    }
    // The bigger dabs measure the shape best.
    let stretch = dabs[1..].iter().map(|d| d.h / d.w).sum::<f32>() / 3.0;
    if !(0.6..=1.7).contains(&stretch) {
        return None;
    }
    let off = [dabs.iter().map(|d| d.off[0]).sum::<f32>() / 4.0, dabs.iter().map(|d| d.off[1]).sum::<f32>() / 4.0];
    Some((widths, stretch, off))
}

/// In game (after F9): paints, measures and erases the test dabs; updates `neon`.
pub fn run(d: &mut Driver, neon: &mut NeonSetup, mesh: ScreenRect, screen: (u32, u32), prof: &Profile) -> Result<()> {
    let mut ctl = NeonControls::new(neon.panel.clone(), prof.ui.clone());
    let probe = Probe::new(mesh, screen);
    let spots = SPOTS.map(|(fx, fy)| probe.pt(fx, fy));
    let dab = |d: &mut Driver, at| draw_stroke(d, &[at], &prof.timing, prof.ui.dab_wiggle, 150.0);
    ctl.frame(d, 0)?;
    ctl.tool(d, NeonTool::Brush)?;
    ctl.color(d, [255, 255, 255])?;
    let (before, after) = probe.before_after(d, |d| {
        for (i, &at) in spots.iter().enumerate() {
            ctl.size(d, i)?;
            dab(d, at)?;
        }
        Ok(())
    })?;
    // Erase whatever happened before judging it, so a failed measurement leaves no marks.
    ctl.tool(d, NeonTool::Eraser)?;
    ctl.size(d, 3)?;
    for _ in 0..2 {
        for &at in &spots {
            dab(d, at)?;
        }
    }
    let local = |p: (i32, i32)| (p.0 - mesh.x, p.1 - mesh.y);
    let found: Vec<Dab> = spots.iter().filter_map(|&p| find_dab(&before, &after, local(p))).collect();
    let Ok(dabs) = <[Dab; 4]>::try_from(found) else { bail!("the test dabs didn't show clearly on the sign") };
    let Some((widths, stretch, off)) = conclude(&dabs) else { bail!("the test dabs came out odd sizes ({dabs:?})") };
    neon.dab_px = widths;
    neon.stretch = stretch;
    neon.offset_px = off;
    neon.measured = true;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::neon_panel::tests::shot;

    #[test]
    fn reads_the_dabs_painted_on_the_small_rectangle() {
        let (Some(before), Some(after)) = (shot("docs/neon/capture-small-rect-animated.png"), shot("docs/neon/capture-small-rect-brushes.png")) else {
            return;
        };
        // Where the user clicked, roughly.
        let spots = [(618, 438), (693, 447), (759, 446), (837, 451)];
        let dabs: Vec<Dab> = spots.iter().map(|&p| find_dab(&before, &after, p).expect("dab")).collect();
        let (w, stretch, _) = conclude(&dabs.try_into().unwrap()).expect("sensible");
        assert!((14.0..=18.0).contains(&w[0]) && (41.0..=47.0).contains(&w[3]), "{w:?}");
        assert!((1.1..=1.3).contains(&stretch), "{stretch}");
    }

    #[test]
    fn odd_sizes_are_refused() {
        let d = |w: f32| Dab { w, h: w, off: [0.0; 2] };
        assert!(conclude(&[d(15.0), d(21.0), d(30.0), d(44.0)]).is_some());
        assert!(conclude(&[d(15.0), d(15.0), d(30.0), d(44.0)]).is_none());
        let tall = |w: f32| Dab { w, h: 3.0 * w, off: [0.0; 2] };
        assert!(conclude(&[tall(15.0), tall(21.0), tall(30.0), tall(44.0)]).is_none());
    }
}
