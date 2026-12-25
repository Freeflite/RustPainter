// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! Saves a screenshot of the primary monitor after a delay (debugging aid).
//!
//! `cargo run -p rustpainter-winio --example screenshot -- 2000 shot.png`

fn main() -> anyhow::Result<()> {
    let mut args = std::env::args().skip(1);
    let delay_ms: f64 = args.next().as_deref().unwrap_or("0").parse()?;
    let out = args.next().unwrap_or_else(|| "screenshot.png".into());
    rustpainter_winio::init();
    rustpainter_winio::timing::sleep_ms(delay_ms);
    rustpainter_winio::capture::capture_screen()?.save(&out)?;
    println!("saved {out}");
    Ok(())
}
