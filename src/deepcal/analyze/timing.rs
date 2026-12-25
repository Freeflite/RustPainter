// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! What each move cost while painting the sheets: every settings change and stroke was
//! timed, so the planner's prices for switching brush, size, opacity, spacing and colour
//! can come from the game instead of guesses.

use super::load::Captured;
use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct Cost {
    /// "brush", "size", "spacing", "opacity", "color", or "stroke, N points".
    pub what: String,
    pub count: usize,
    pub median_s: f32,
    pub mean_s: f32,
}

pub fn analyze(caps: &[Captured]) -> Vec<Cost> {
    let mut by: Vec<(String, Vec<f32>)> = Vec::new();
    for log in caps.iter().filter_map(|c| c.log.as_ref()) {
        for (what, s) in &log.actions {
            let name = match what.strip_prefix("stroke:") {
                Some("1") => "click".to_string(),
                Some(n) => format!("drag, {n} points"),
                None => what.clone(),
            };
            match by.iter_mut().find(|b| b.0 == name) {
                Some(b) => b.1.push(*s),
                None => by.push((name, vec![*s])),
            }
        }
    }
    let order = ["brush", "spacing", "size", "opacity", "color", "click"];
    by.sort_by_key(|b| (order.iter().position(|o| *o == b.0).unwrap_or(order.len()), b.0.len(), b.0.clone()));
    by.into_iter()
        .map(|(what, mut v)| {
            v.sort_by(f32::total_cmp);
            let mean = v.iter().sum::<f32>() / v.len() as f32;
            Cost { what, count: v.len(), median_s: v[v.len() / 2], mean_s: mean }
        })
        .collect()
}
