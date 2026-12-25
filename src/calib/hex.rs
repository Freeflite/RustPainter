// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! Checks that typing into the hex field changes the colour, and whether it wants a '#'.

use super::session::Session;
use anyhow::{bail, Result};
use rustpainter_core::color::to_hex;

/// Every channel different and no repeated digits, so a dropped or doubled keystroke
/// can't still land close to the right colour (FFFFFF/FF00FF-style colours can).
const TEST_COLORS: [[u8; 3]; 3] = [[0x1E, 0x90, 0xE4], [0xD2, 0x69, 0x1B], [0x0C, 0x3A, 0x57]];

/// Returns the prefix the hex field needs ("" or "#").
pub fn run(s: &mut Session) -> Result<String> {
    for prefix in ["", "#"] {
        s.ctl.set_hex_prefix(prefix);
        if try_prefix(s, prefix)? {
            return Ok(prefix.to_string());
        }
    }
    bail!(
        "typing into the hex field didn't change the colour preview. Check the markers in \
         setup/check.png and run `rustpainter setup` again. If the game didn't react to any \
         clicks, run this terminal as administrator"
    )
}

fn try_prefix(s: &mut Session, prefix: &str) -> Result<bool> {
    for c in TEST_COLORS {
        s.color(c)?;
        let got = s.ctl.preview_color()?;
        let ok = s.ctl.preview_matches(got, c);
        let shown = if prefix.is_empty() { "no #" } else { "with #" };
        s.say(format!("  typed {} ({shown}): preview shows {} {}", to_hex(c), to_hex(got), if ok { "ok" } else { "no match" }));
        if !ok {
            return Ok(false);
        }
    }
    Ok(true)
}
