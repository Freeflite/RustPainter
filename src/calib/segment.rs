// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! Does one long mouse jump with the button held draw an unbroken line? If so, long
//! straight strokes cost a single move.

use super::probe;
use super::session::Session;
use anyhow::Result;

const LENGTHS: [f32; 4] = [0.1, 0.25, 0.5, 0.85];

/// Longest jump that stayed unbroken, in screen px (0 = any length works).
pub fn run(s: &mut Session, size: f32, radius: f32) -> Result<f32> {
    s.size(size)?;
    let mut longest_ok = None;
    let mut all_ok = true;
    for (k, &frac) in LENGTHS.iter().enumerate() {
        s.color(s.test_color(k))?;
        let y = 0.26 + 0.05 * k as f32;
        let (a, b) = (s.probe.pt(0.075, y), s.probe.pt(0.075 + frac, y));
        let mask = s.changes(|d| probe::drag(d, &[a, b], 120.0, 120.0))?;
        let cover = mask.coverage(s.probe.local(a), s.probe.local(b), radius + 1.0);
        let ok = cover >= 0.95;
        let len = (b.0 - a.0) as f32;
        s.say(format!("  {len:>4.0} px in one jump: {:.0}% drawn {}", cover * 100.0, if ok { "ok" } else { "broken" }));
        s.mark(s.probe.local(b), ok);
        if !ok {
            all_ok = false;
            break;
        }
        longest_ok = Some(len);
    }
    Ok(match longest_ok {
        Some(_) if all_ok => {
            s.say("  => any length works in one move");
            0.0
        }
        Some(len) => {
            s.say(format!("  => long strokes will be split every {len:.0} px"));
            len
        }
        None => {
            s.say("  => even short jumps break; strokes will move in 8 px steps");
            8.0
        }
    })
}
