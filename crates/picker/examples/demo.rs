// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! Shows the picker over a synthetic "screenshot" and prints the outcome.
//!
//! `cargo run -p rustpainter-picker --example demo`

use image::{Rgb, RgbImage};
use rustpainter_picker::{pick_regions, Marker, Rect, Step};
use windows_sys::Win32::UI::HiDpi::{
    SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_CXSCREEN, SM_CYSCREEN};

fn main() -> anyhow::Result<()> {
    // Physical pixels, so the image matches the primary monitor 1:1.
    // SAFETY: plain Win32 calls; a failed awareness change is harmless here.
    let (w, h) = unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN))
    };
    let shot = synthetic(w.max(640) as u32, h.max(480) as u32);
    let steps = [
        Step { title: "Drag a box around the CANVAS", hint: "Double-click inside the box to confirm it" },
        Step {
            title: "Drag a box around the CONTROLS",
            hint: "Include the brush, size, opacity and color fields",
        },
    ];
    let review = |boxes: &[Rect]| -> Vec<Marker> {
        let Some(c) = boxes.get(1) else {
            return Vec::new();
        };
        let at = |fx: f32, fy: f32, label: &str| Marker {
            x: c.x + (c.w as f32 * fx) as i32,
            y: c.y + (c.h as f32 * fy) as i32,
            label: label.to_owned(),
        };
        vec![at(0.5, 0.2, "brush size"), at(0.5, 0.5, "opacity"), at(0.5, 0.8, "hex color")]
    };
    let outcome = pick_regions(&shot, &steps, &review)?;
    println!("{outcome:?}");
    Ok(())
}

/// A diagonal gradient with a light "canvas" and a grey "control panel" with buttons.
fn synthetic(w: u32, h: u32) -> RgbImage {
    let mut img = RgbImage::from_fn(w, h, |x, y| {
        let (fx, fy) = (x as f32 / w as f32, y as f32 / h as f32);
        Rgb([(40.0 + 80.0 * fx) as u8, (50.0 + 60.0 * fy) as u8, (90.0 + 60.0 * (1.0 - fx)) as u8])
    });
    let mut rect = |x0: f32, y0: f32, x1: f32, y1: f32, color: [u8; 3]| {
        let (x0, x1) = ((x0 * w as f32) as u32, (x1 * w as f32) as u32);
        let (y0, y1) = ((y0 * h as f32) as u32, (y1 * h as f32) as u32);
        for y in y0..y1.min(h) {
            for x in x0..x1.min(w) {
                img.put_pixel(x, y, Rgb(color));
            }
        }
    };
    rect(0.20, 0.15, 0.62, 0.85, [245, 240, 230]); // canvas
    rect(0.70, 0.15, 0.88, 0.85, [70, 70, 75]); // control panel
    for (i, color) in [[200, 60, 60], [60, 180, 90], [70, 110, 220]].into_iter().enumerate() {
        let y = 0.25 + 0.25 * i as f32;
        rect(0.73, y - 0.03, 0.85, y + 0.03, color); // controls
    }
    img
}
