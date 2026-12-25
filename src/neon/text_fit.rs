// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! Text laid out to be as big as it can be on the sign: as typed when it has its own line
//! breaks, else whichever of one to three lines (split as evenly as the words allow)
//! lets the letters grow the most. On a wide sign a long line makes small letters that
//! the smallest brush can't draw clearly.

use anyhow::Result;
use image::RgbaImage;

/// More lines must make the letters at least this much bigger to be worth it.
const WORTH: f32 = 1.08;

/// `words` split into `lines` lines with the longest line as short as possible.
pub fn balanced(words: &[&str], lines: usize) -> Option<String> {
    if lines == 0 || lines > words.len() {
        return None;
    }
    let len = |ws: &[&str]| ws.iter().map(|w| w.chars().count()).sum::<usize>() + ws.len().saturating_sub(1);
    // Every way to place the line breaks (at most a few hundred for real signs).
    fn splits(n: usize, lines: usize, from: usize) -> Vec<Vec<usize>> {
        if lines == 1 {
            return vec![vec![n]];
        }
        (from + 1..=n - lines + 1)
            .flat_map(|cut| splits(n, lines - 1, cut).into_iter().map(move |mut rest| {
                rest.insert(0, cut);
                rest
            }))
            .collect()
    }
    let best = splits(words.len(), lines, 0).into_iter().min_by_key(|ends| {
        let mut start = 0;
        ends.iter()
            .map(|&end| {
                let l = len(&words[start..end]);
                start = end;
                l
            })
            .max()
            .unwrap_or(0)
    })?;
    let mut start = 0;
    let rows: Vec<String> = best
        .iter()
        .map(|&end| {
            let row = words[start..end].join(" ");
            start = end;
            row
        })
        .collect();
    Some(rows.join("\n"))
}

/// The layout of `text` that draws biggest in a `w` x `h` area, using `render` to draw.
pub fn best(text: &str, w: u32, h: u32, render: impl Fn(&str) -> Result<RgbaImage>) -> Result<String> {
    if text.contains('\n') {
        return Ok(text.to_string());
    }
    let words: Vec<&str> = text.split_whitespace().collect();
    let mut chosen = (text.to_string(), 0.0f32);
    for lines in 1..=words.len().min(3) {
        let Some(layout) = balanced(&words, lines) else { continue };
        let img = render(&layout)?;
        let scale = (w as f32 / img.width().max(1) as f32).min(h as f32 / img.height().max(1) as f32);
        if scale > chosen.1 * WORTH {
            chosen = (layout, scale);
        }
    }
    Ok(chosen.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_split_as_evenly_as_the_words_allow() {
        let w = ["Eat", "At", "Joe's"];
        assert_eq!(balanced(&w, 1).unwrap(), "Eat At Joe's");
        assert_eq!(balanced(&w, 2).unwrap(), "Eat At\nJoe's");
        assert_eq!(balanced(&w, 3).unwrap(), "Eat\nAt\nJoe's");
        assert!(balanced(&w, 4).is_none());
        let long = ["WE", "ARE", "OPEN", "ALL", "NIGHT", "LONG"];
        assert_eq!(balanced(&long, 2).unwrap(), "WE ARE OPEN\nALL NIGHT LONG");
    }

    #[test]
    fn the_layout_with_the_biggest_letters_wins() {
        // Each character 10 x 20 px; lines stack.
        let render = |t: &str| {
            let cols = t.lines().map(|l| l.chars().count()).max().unwrap_or(1) as u32;
            Ok(RgbaImage::new(10 * cols, 20 * t.lines().count() as u32))
        };
        // A wide sign: one line fits best.
        assert_eq!(best("Eat At Joe's", 1000, 100, render).unwrap(), "Eat At Joe's");
        // A squarer sign: two lines make bigger letters.
        assert_eq!(best("Eat At Joe's", 400, 300, render).unwrap(), "Eat At\nJoe's");
        // The user's own line breaks stay.
        assert_eq!(best("Eat\nAt Joe's", 400, 300, render).unwrap(), "Eat\nAt Joe's");
    }
}
