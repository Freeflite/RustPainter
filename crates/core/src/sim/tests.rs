// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! Simulator tests: the dab model, compositing, and the old hard-brush results.

use super::*;
use crate::geom::stroke;
use crate::planner::BrushKind::{Hard, Soft};
use crate::planner::Step;

fn plan(w: usize, h: usize, steps: Vec<Step>) -> Plan {
    Plan { width: w, height: h, palette: vec![], order: vec![], steps, unpainted_pixels: 0 }
}

/// The soft brush's falloff at squared distance ratio `q2`.
fn soft_shape(q2: f32) -> f32 {
    (1.0 - q2).powf(Soft.model().falloff)
}

#[test]
fn dabs_follow_the_built_in_brushes() {
    let k = Soft.model().strength(0.5);
    let a = |d: f32| dab_alpha(Soft, 4.0, 0.5, d * d);
    assert_eq!(a(0.0), k);
    assert!((a(2.0) - k * soft_shape(0.25)).abs() < 1e-6);
    assert!((a(3.0) - k * soft_shape(9.0 / 16.0)).abs() < 1e-6);
    assert_eq!(a(4.0), 0.0);
    assert!(k < 0.25, "the soft brush is faint: {k}");
    let hard = Hard.model().strength(0.5);
    assert_eq!(dab_alpha(Hard, 4.0, 0.5, 16.0), hard);
    assert_eq!(dab_alpha(Hard, 4.0, 0.5, 16.5), 0.0);
}

#[test]
fn dabs_keep_their_spacing_around_corners() {
    let pts = [[0.0, 0.0], [3.0, 0.0], [3.0, 3.0]];
    assert_eq!(dab_centres(&pts, 2.0), vec![[0.0, 0.0], [2.0, 0.0], [3.0, 1.0], [3.0, 3.0]]);
    assert_eq!(dab_centres(&pts, 1.0).len(), 7);
    assert_eq!(dab_centres(&[[5.0, 5.0]], 1.0), vec![[5.0, 5.0]]);
}

/// Alpha on the centre line of a soft stroke (radius 4, dabs 1 px apart).
fn centre_alpha(builds_up: bool, opacity: f32) -> f32 {
    let w = 40;
    let mut m = StrokeMask::new(w, 9);
    let st = Step { color: 1, radius: 4.0, opacity, brush: Soft, strokes: vec![] };
    m.paint(&st, &[[5.0, 4.0], [35.0, 4.0]], &DabModel { builds_up, ..Default::default() });
    m.alpha[4 * w + 20]
}

#[test]
fn soft_stroke_builds_up_or_caps() {
    let k = Soft.model().strength(1.0);
    assert!((centre_alpha(false, 1.0) - k).abs() < 1e-6);
    // Dabs at dx = -3..=3 reach the pixel; each composites in turn.
    let want = 1.0 - (-3..=3).map(|dx: i32| 1.0 - k * soft_shape((dx * dx) as f32 / 16.0)).product::<f32>();
    assert!((centre_alpha(true, 1.0) - want).abs() < 1e-5);
    assert!(want > 2.0 * k);
}

#[test]
fn strokes_composite_one_after_another() {
    let line = vec![[5.0, 4.0], [35.0, 4.0]];
    let st = Step { color: 1, radius: 4.0, opacity: 0.5, brush: Soft, strokes: vec![line.clone(), line] };
    let p = plan(40, 9, vec![st]);
    let base = base_canvas(40, 9, Some([0, 0, 0]));
    let capped = render(&p, &[[0, 0, 0], [200, 100, 0]], &base, &DabModel { builds_up: false, ..Default::default() }, |_, _, _| {});
    let k = Soft.model().strength(0.5);
    let two = 1.0 - (1.0 - k) * (1.0 - k);
    assert!((capped[4 * 40 + 20][0] - 200.0 * two).abs() < 1e-3);
    assert!((capped[4 * 40 + 20][1] - 100.0 * two).abs() < 1e-3);
}

/// The renderer from before brush types and opacity models.
fn old_render(plan: &Plan, palette: &[Rgb], base: &[Px]) -> Vec<Px> {
    let (w, h) = (plan.width, plan.height);
    let (mut img, mut mask, mut touched) = (base.to_vec(), vec![false; w * h], Vec::new());
    for step in &plan.steps {
        let c = palette[step.color];
        let (col, a) = ([c[0] as f32, c[1] as f32, c[2] as f32], step.opacity.clamp(0.0, 1.0));
        for s in &step.strokes {
            stroke(w, h, s, step.radius, |i| {
                if !mask[i] {
                    mask[i] = true;
                    touched.push(i);
                }
            });
            for &i in &touched {
                let p: &mut Px = &mut img[i];
                (0..3).for_each(|ch| p[ch] += (col[ch] - p[ch]) * a);
                mask[i] = false;
            }
            touched.clear();
        }
    }
    img
}

#[test]
fn hard_opaque_plans_render_as_before() {
    let st = |color, radius, strokes| Step { color, radius, opacity: 1.0, brush: Hard, strokes };
    let steps = vec![
        st(0, 11.3, vec![vec![[0.0, 5.0], [47.0, 5.0]], vec![[47.0, 25.0], [0.0, 25.0]]]),
        st(1, 2.0, vec![vec![[3.3, 4.1], [20.7, 30.2], [40.0, 2.0]], vec![[10.0, 10.0]]]),
        st(2, 0.5, vec![vec![[1.0, 1.0], [46.0, 38.0]], vec![[30.5, 20.5]]]),
        st(0, 0.8, vec![vec![[2.0, 37.0], [45.0, 37.0], [44.0, 12.0]]]),
    ];
    let p = plan(48, 40, steps);
    let palette: Vec<Rgb> = vec![[12, 200, 7], [250, 3, 99], [1, 2, 3]];
    let base = base_canvas(48, 40, None);
    for builds_up in [true, false] {
        let dabs = DabModel { builds_up, ..Default::default() };
        assert_eq!(render(&p, &palette, &base, &dabs, |_, _, _| {}), old_render(&p, &palette, &base));
    }
}
