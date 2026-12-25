// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! The game's brushes and what one click of each leaves, built in from deep calibration
//! (`rustpainter deepcal`) so nobody has to run it again: how a brush paints is the
//! game's, not the PC's. The numbers are in `measured`.
//!
//! A click of radius R (the planned radius; the painter types the SIZE that brings the
//! mark's edge there, see `Model::reach`) at typed opacity o:
//! * a smooth brush leaves alpha `strength(o) * (1 - (d/R)^2)^falloff` at distance d;
//! * a textured brush paints flecks at full `strength(o)`, each pixel with the chance
//!   `min(1, density * (1 - (d/R)^2)^falloff)`.
//!
//! Within one drag the dabs never add up: a pixel keeps its strongest dab (for flecks:
//! it is painted if any dab's flecks land on it). Separate strokes composite in turn.
//! Colours mix on the typed (sRGB) values.

mod measured;

pub use measured::MARK_OFFSET_PX;

use crate::geom::{Tip, EPS};
use serde::Serialize;

/// Which in-game brush a step uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum BrushKind {
    /// Hard round: crisp edges (flat colour, and glazes at low opacity).
    #[default]
    Hard,
    /// Soft round: a faint haze, at most about a tenth of the colour per stroke.
    Soft,
    /// Hard square: crisp square dabs (pixel art).
    Square,
    /// Medium round: a smooth blob that fades out to its edge (soft glazes, glows).
    Medium,
    /// Rough round: a mottled stamp, the same on every click (stone, bark).
    Rough,
    /// Splatter A: scattered flecks, different on every click (foliage, gravel).
    SplatterA,
    /// Splatter B: a solid core with flecks around it, different on every click.
    SplatterB,
}

pub const ALL: [BrushKind; 7] =
    [BrushKind::Hard, BrushKind::Soft, BrushKind::Square, BrushKind::Medium, BrushKind::Rough, BrushKind::SplatterA, BrushKind::SplatterB];

/// The brushes that paint flecks.
pub const TEXTURED: [BrushKind; 3] = [BrushKind::Rough, BrushKind::SplatterA, BrushKind::SplatterB];

impl BrushKind {
    /// The tip shape that decides which pixels a dab covers.
    pub fn tip(self) -> Tip {
        if self == BrushKind::Square {
            Tip::Square
        } else {
            Tip::Round
        }
    }

    /// What one click of this brush leaves.
    pub fn model(self) -> &'static Model {
        measured::model(self)
    }

    /// A short name for summaries.
    pub fn name(self) -> &'static str {
        match self {
            BrushKind::Hard => "hard",
            BrushKind::Soft => "soft",
            BrushKind::Square => "square",
            BrushKind::Medium => "medium",
            BrushKind::Rough => "rough",
            BrushKind::SplatterA => "splatter A",
            BrushKind::SplatterB => "splatter B",
        }
    }
}

/// Flecks instead of a smooth mark.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Texture {
    /// Share of pixels a click paints at its centre; above 1 means a solid core that
    /// breaks up further out.
    pub density: f32,
    /// Different flecks on every click (splatters); otherwise the same stamp (rough).
    pub random: bool,
}

/// What one click of a brush leaves.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Model {
    /// The mark's edge (or half-width, for the square) over the hard brush's radius at the
    /// same SIZE. The painter types the SIZE that brings the edge to the planned radius.
    pub reach: f32,
    /// How the mark fades toward its edge, `(1 - (d/R)^2)^falloff` (0 = solid to the
    /// edge): how the paint thins, or for flecks how their chance falls.
    pub falloff: f32,
    /// Alpha where the brush paints, for typed opacities, as (opacity, alpha) points in
    /// rising order; straight lines between them and from (0, 0) to the first.
    pub strength: &'static [(f32, f32)],
    pub texture: Option<Texture>,
}

impl Model {
    /// Alpha where the brush paints, at typed `opacity`.
    pub fn strength(&self, opacity: f32) -> f32 {
        let x = opacity.clamp(0.0, 1.0);
        let mut prev = (0.0, 0.0);
        for &p in self.strength {
            if x <= p.0 {
                let span = p.0 - prev.0;
                return if span <= 0.0 { p.1 } else { prev.1 + (p.1 - prev.1) * (x - prev.0) / span };
            }
            prev = p;
        }
        prev.1
    }

    /// Solid to the edge with no flecks: a drag is the union of its dabs at one alpha.
    pub fn flat(&self) -> bool {
        self.falloff == 0.0 && self.texture.is_none()
    }

    /// The fade at distance² `d2` from the centre of a click of radius² `r2` (0 outside).
    pub fn shape(&self, d2: f32, r2: f32) -> f32 {
        if d2 > r2 + EPS {
            0.0
        } else if self.falloff == 0.0 {
            1.0
        } else {
            (1.0 - d2 / r2).max(0.0).powf(self.falloff)
        }
    }

    /// The chance a click paints a pixel at distance² `d2` (1 inside a smooth mark).
    pub fn hit_chance(&self, d2: f32, r2: f32) -> f32 {
        let s = self.shape(d2, r2);
        match self.texture {
            Some(t) => (t.density * s).min(1.0),
            None => f32::from(s > 0.0),
        }
    }

    /// Alpha a painted pixel at distance² `d2` gets.
    pub fn hit_alpha(&self, opacity: f32, d2: f32, r2: f32) -> f32 {
        match self.texture {
            Some(_) => self.strength(opacity),
            None => self.strength(opacity) * self.shape(d2, r2),
        }
    }

    /// Mean alpha a click leaves at distance² `d2` (flecks averaged out).
    pub fn alpha(&self, opacity: f32, d2: f32, r2: f32) -> f32 {
        self.hit_chance(d2, r2) * self.hit_alpha(opacity, d2, r2)
    }

    /// The typed opacity (two decimals) whose strength comes closest to `a`.
    pub fn opacity_for(&self, a: f32) -> f32 {
        (1..=100).map(|o| o as f32 / 100.0).min_by(|&x, &y| (self.strength(x) - a).abs().total_cmp(&(self.strength(y) - a).abs())).unwrap_or(1.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RAMP: Model = Model { reach: 1.0, falloff: 2.0, strength: &[(0.5, 0.2), (1.0, 0.3)], texture: None };
    const FLECKS: Model = Model { reach: 1.0, falloff: 1.0, strength: &[(1.0, 0.9)], texture: Some(Texture { density: 1.5, random: true }) };

    #[test]
    fn strength_follows_the_points() {
        assert_eq!(RAMP.strength(0.0), 0.0);
        assert!((RAMP.strength(0.25) - 0.1).abs() < 1e-6);
        assert!((RAMP.strength(0.75) - 0.25).abs() < 1e-6);
        assert_eq!(RAMP.strength(2.0), 0.3);
        assert_eq!(RAMP.opacity_for(0.1), 0.25);
    }

    #[test]
    fn marks_fade_and_end_at_the_edge() {
        let r2 = 16.0;
        assert!((RAMP.alpha(1.0, 0.0, r2) - 0.3).abs() < 1e-6);
        assert!((RAMP.alpha(1.0, 8.0, r2) - 0.3 * 0.25).abs() < 1e-6);
        assert_eq!(RAMP.alpha(1.0, 17.0, r2), 0.0);
        let hard = BrushKind::Hard.model();
        assert!(hard.flat() && hard.reach == 1.0);
        assert_eq!(hard.alpha(1.0, r2, r2), hard.strength(1.0));
    }

    #[test]
    fn flecks_have_a_solid_core_and_thin_out() {
        let r2 = 16.0;
        // density 1.5 * (1 - 4/16) = 1.125: always painted near the centre.
        assert_eq!(FLECKS.hit_chance(4.0, r2), 1.0);
        assert!((FLECKS.hit_chance(12.0, r2) - 0.375).abs() < 1e-6);
        assert_eq!(FLECKS.hit_alpha(1.0, 12.0, r2), 0.9);
        assert!((FLECKS.alpha(1.0, 12.0, r2) - 0.3375).abs() < 1e-6);
        assert!(!FLECKS.flat());
    }

    #[test]
    fn every_brush_is_described() {
        for k in ALL {
            let m = k.model();
            assert!(m.reach > 0.3 && m.reach < 3.0, "{k:?}");
            assert!(m.strength.windows(2).all(|w| w[0].0 < w[1].0 && w[0].1 <= w[1].1), "{k:?}");
            assert!(m.strength(1.0) > 0.0 && m.strength(1.0) <= 1.0, "{k:?}");
            assert_eq!(m.texture.is_some(), TEXTURED.contains(&k), "{k:?}");
        }
    }
}
