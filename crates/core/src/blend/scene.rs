// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! What the step-back error (`seen`) compares a plan against: the source, sharp and
//! blurred, and the canvas before painting.

use crate::color::Lab;
use crate::planner::{PlanInput, UNPAINTED};
use crate::seen::{lab, Blur, SIGMA};
use crate::sim::{self, Px};
use image::RgbImage;

pub struct Scene {
    pub blur: Blur,
    /// Palette colours.
    pub palette: Vec<Px>,
    /// The canvas before painting (None = never painted) and how the simulator shows it.
    pub start: Vec<Option<Px>>,
    pub blank: Vec<Px>,
    /// The source in Oklab, sharp and blurred.
    pub src: Vec<Lab>,
    pub bsrc: Vec<Lab>,
}

impl Scene {
    pub fn new(inp: &PlanInput, source: &RgbImage) -> Self {
        let (w, h) = (inp.width, inp.height);
        let blur = Blur::new(w, h, SIGMA);
        let src_px: Vec<Px> = source.pixels().map(|p| p.0.map(f32::from)).collect();
        let src = src_px.iter().map(|&p| lab(p)).collect();
        let bsrc = blur.apply(&src_px).into_iter().map(lab).collect();
        let palette: Vec<Px> = inp.palette.iter().map(|c| c.map(f32::from)).collect();
        let start = inp.start.iter().map(|&s| (s != UNPAINTED).then(|| palette[s as usize])).collect();
        Self { blank: sim::base_canvas(w, h, None), blur, palette, start, src, bsrc }
    }
}

