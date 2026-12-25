// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! One file per subcommand.

use crate::out::say;
pub mod calibrate;
pub mod deepcal;
mod measure_sign;
mod neon_cmd;
mod neon_setup;
pub mod paint;
pub mod plan;
pub mod setup;

use crate::game::driver::Stopped;

/// Prints why a run stopped if the user stopped it; returns other errors unchanged.
pub fn report_stop(e: anyhow::Error) -> anyhow::Result<()> {
    match e.downcast_ref::<Stopped>() {
        Some(s) => {
            say!("\n{}", capitalize(&s.to_string()));
            Ok(())
        }
        None => Err(e),
    }
}

fn capitalize(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}

/// Takes the one-at-a-time lock (held until the returned value is dropped), so two
/// terminals can't both wait for F9 and then fight over the mouse.
pub fn claim_lock() -> anyhow::Result<rustpainter_winio::instance::InstanceLock> {
    rustpainter_winio::instance::claim("RustPainter").ok_or_else(|| {
        anyhow::anyhow!(
            "another RustPainter is already waiting for F9 or painting in another terminal. \
             Finish or cancel that one first (Esc while it waits, F9 while it paints)"
        )
    })
}

/// Waits for F9 (start) or Esc (cancel). True means start.
pub fn wait_for_f9() -> bool {
    use rustpainter_winio::{keys, timing};
    let wait_release = |k| {
        while keys::is_down(k) {
            timing::sleep_ms(15.0);
        }
    };
    wait_release(keys::F9);
    wait_release(keys::ESCAPE);
    let go = loop {
        if keys::is_down(keys::F9) {
            wait_release(keys::F9);
            break true;
        }
        if keys::is_down(keys::ESCAPE) || crate::out::stop_requested() {
            wait_release(keys::ESCAPE);
            break false;
        }
        timing::sleep_ms(15.0);
    };
    if !go {
        say!("Cancelled.");
    }
    go
}
