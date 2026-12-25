// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! Looking at real pictures: plans the sample pictures in the project folder and writes
//! their previews to the folder named by `NEON_PREVIEW_DIR`. Run by hand:
//! `NEON_PREVIEW_DIR=... cargo test --release -p rustpainter-core neon_samples -- --ignored`

use super::pictures::BRUSHES;
use crate::neon::*;
use std::path::Path;
use std::time::Instant;

#[test]
#[ignore = "writes preview pictures; run by hand"]
fn neon_samples() {
    let Ok(dir) = std::env::var("NEON_PREVIEW_DIR") else { return };
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    for name in ["logo.jpg", "Tiger.jpg", "Scorpion.png", "Lizard.png", "beachGarden.png"] {
        let Ok(img) = image::open(root.join(name)) else { continue };
        let pic = fit(&img.to_rgba8(), 240, 240, 1.0);
        for (tag, style) in [("auto", NeonStyle::Auto), ("filled", NeonStyle::Filled)] {
            let start = Instant::now();
            let plan = plan(std::slice::from_ref(&pic), &BRUSHES, &NeonCfg { style, ..NeonCfg::default() });
            let secs = start.elapsed().as_secs_f64();
            let f = &plan.frames[0];
            let strokes: usize = f.steps.iter().map(|s| s.strokes.len()).sum();
            let paint = estimate(&plan, &default_timing());
            eprintln!(
                "{name} {tag}: {:?}, {} steps, {strokes} strokes, missed {}, planned in {secs:.2} s, paints in {paint:.0} s",
                plan.style,
                f.steps.len(),
                f.missed
            );
            preview(&plan, 0, 1.0, 3).save(Path::new(&dir).join(format!("{name}-{tag}.png"))).unwrap();
        }
    }
}
