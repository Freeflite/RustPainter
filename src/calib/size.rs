// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! Measures how the SIZE field maps to the brush radius on screen by painting one dab per
//! size and measuring it.

use super::dab;
use super::measure::fit_line;
use super::probe;
use super::session::Session;
use anyhow::{Context, Result};

const SIZES: [f32; 9] = [0.25, 0.5, 1.0, 2.0, 4.0, 8.0, 16.0, 32.0, 64.0];
/// A dab counts as bigger than the last one when it's at least this much wider.
const GROWTH: f32 = 1.15;
/// Dabs at least this wide (screen px) measure reliably.
const RELIABLE_PX: f32 = 4.0;
/// A dot can't be placed more finely than one screen pixel.
const MIN_RADIUS_PX: f32 = 0.5;

/// Brush radius in screen px = SIZE x scale + offset.
#[derive(Debug, Clone, Copy)]
pub struct SizeFit {
    pub scale: f32,
    pub offset: f32,
    /// The game only paints a dab once the mouse moves while pressed.
    pub wiggle: bool,
    /// The finest brush's SIZE and its radius in screen px.
    pub smallest_size: f32,
    pub smallest_radius: f32,
    /// Largest radius measured before dabs stopped growing (the game may cap SIZE).
    pub largest_radius: f32,
}

impl SizeFit {
    pub fn size_for_radius(&self, r: f32) -> f32 {
        ((r - self.offset) / self.scale).max(0.01)
    }

    pub fn radius_for_size(&self, size: f32) -> f32 {
        size * self.scale + self.offset
    }
}

pub fn run(s: &mut Session) -> Result<SizeFit> {
    let mut wiggle = false;
    let mut found: Vec<(f32, f32)> = Vec::new();
    let max_dia = s.probe.canvas.w as f32 * 0.2;
    for (k, &size) in SIZES.iter().enumerate() {
        s.color(s.test_color(k))?;
        s.size(size)?;
        let p = s.probe.pt(0.05 + 0.1125 * k as f32, 0.10);
        let at = s.probe.local(p);
        let (mut before, mut after) = s.probe.before_after(s.d, |d| probe::dab(d, p, 100.0, wiggle))?;
        if dab::measure(&before, &after, at).is_none() && found.is_empty() && size >= 1.0 && !wiggle {
            s.say("  a plain click painted nothing; retrying with a tiny drag");
            wiggle = true;
            (before, after) = s.probe.before_after(s.d, |d| probe::dab(d, p, 100.0, true))?;
        }
        match dab::measure(&before, &after, at) {
            Some(m) if !m.touches_border => {
                let dia = m.diameter;
                if size >= 4.0 && found.last().is_some_and(|&(_, prev)| dia < prev * GROWTH) {
                    s.say(format!("  size {size:>5.2}: dab {dia:.1} px across, no bigger: the game caps SIZE here"));
                    break;
                }
                s.say(format!("  size {size:>5.2}: dab {dia:.1} px across"));
                s.mark(at, true);
                found.push((size, dia));
                if dia > max_dia {
                    break;
                }
            }
            Some(_) => {
                s.say(format!("  size {size:>5.2}: dab ran off the canvas, stopping here"));
                break;
            }
            None => {
                s.say(format!("  size {size:>5.2}: nothing painted"));
                s.mark(at, false);
            }
        }
    }
    // Tiny sizes may all give the game's minimum dot: fit from where dabs start growing.
    let start = growth_start(&found);
    if start > 0 {
        s.say(format!("  sizes up to {:.2} all give the smallest dot", found[start].0));
    }
    let growing = &found[start..];
    // Dots only a pixel or two wide are too faint to measure reliably, so fit the size line
    // on the clearly visible dabs.
    let visible: Vec<(f32, f32)> = growing.iter().copied().filter(|&(_, d)| d >= RELIABLE_PX).collect();
    let pts = if visible.len() >= 2 { &visible[..] } else { growing };
    let (a, b) = fit_line(pts).context(
        "fewer than two test dabs showed up, so brush sizes couldn't be measured. Is the canvas box \
         right (setup/check.png) and the sign editor open?",
    )?;
    let (scale, offset) = (a / 2.0, b / 2.0);
    // The finest brush is SIZE 1 (the game's usual minimum) unless a
    // smaller SIZE visibly painted a smaller dot. Its size comes from the fitted line,
    // since a dot that small is too faint to measure directly.
    let smallest_size = if growing[0].0 < 1.0 { growing[0].0 } else { 1.0 };
    let smallest_radius = (smallest_size * scale + offset).max(MIN_RADIUS_PX);
    let largest_radius = growing[growing.len() - 1].1 / 2.0;
    let fit = SizeFit { scale, offset, wiggle, smallest_size, smallest_radius, largest_radius };
    s.say(format!(
        "  => radius = SIZE x {scale:.3} {offset:+.2} px; finest brush SIZE {smallest_size} = a {:.1} px dot",
        2.0 * smallest_radius
    ));
    Ok(fit)
}

/// Index of the first measurement from which dabs keep getting bigger (earlier ones are
/// the game's minimum dot, repeated).
fn growth_start(found: &[(f32, f32)]) -> usize {
    (0..found.len().saturating_sub(1)).find(|&i| found[i + 1].1 >= found[i].1 * GROWTH).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::growth_start;

    #[test]
    fn skips_repeated_minimum_dots() {
        assert_eq!(growth_start(&[(0.25, 5.0), (0.5, 5.0), (1.0, 5.0), (2.0, 8.0), (4.0, 11.5)]), 2);
        assert_eq!(growth_start(&[(0.25, 2.5), (0.5, 3.4), (1.0, 5.0), (2.0, 8.0)]), 0);
        assert_eq!(growth_start(&[(1.0, 5.0), (2.0, 8.0)]), 0);
    }
}
