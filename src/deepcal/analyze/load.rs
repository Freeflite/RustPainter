// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! The captured sheets as the analysis reads them: each painted sheet's screenshots and
//! timing log. Sheets that weren't painted (or finished) are left out.

use crate::deepcal::spec::Sheet;
use crate::deepcal::store::{SheetLog, Store};
use image::RgbImage;
use std::fs;
use std::path::Path;

/// A canvas screenshot. Colours come out 0..1, exactly as captured.
pub struct Shot {
    pub w: i32,
    pub h: i32,
    img: RgbImage,
}

impl Shot {
    pub fn new(img: RgbImage) -> Self {
        Self { w: img.width() as i32, h: img.height() as i32, img }
    }

    fn load(path: &Path) -> Option<Self> {
        image::open(path).ok().map(|i| Self::new(i.to_rgb8()))
    }

    /// The colour at canvas pixel (x, y), clamped to the image.
    pub fn at(&self, x: i32, y: i32) -> [f32; 3] {
        let p = self.img.get_pixel(x.clamp(0, self.w - 1) as u32, y.clamp(0, self.h - 1) as u32).0;
        p.map(|v| v as f32 / 255.0)
    }

    /// Mean colour over the rectangle x, y, w, h.
    pub fn mean(&self, r: [i32; 4]) -> [f32; 3] {
        let mut s = [0.0f32; 3];
        let mut n = 0.0;
        for y in r[1]..r[1] + r[3] {
            for x in r[0]..r[0] + r[2] {
                let p = self.at(x, y);
                (0..3).for_each(|c| s[c] += p[c]);
                n += 1.0;
            }
        }
        s.map(|v| v / f32::max(n, 1.0))
    }
}

/// One painted sheet.
pub struct Captured<'a> {
    pub index: usize,
    pub sheet: &'a Sheet,
    pub ground: Shot,
    pub bases: Option<Shot>,
    pub after: Shot,
    pub log: Option<SheetLog>,
}

impl Captured<'_> {
    /// The canvas as it was just before the tests: the base colours, else the ground.
    pub fn before(&self) -> &Shot {
        self.bases.as_ref().unwrap_or(&self.ground)
    }
}

/// Every sheet of `program` that was painted to the end.
pub fn load<'a>(store: &Store, program: &'a [Sheet]) -> Vec<Captured<'a>> {
    program
        .iter()
        .enumerate()
        .filter(|&(i, s)| store.is_done(i, s))
        .filter_map(|(i, s)| {
            let dir = store.sheet_dir(i, s);
            let log = fs::read_to_string(dir.join("log.json")).ok().and_then(|t| serde_json::from_str(&t).ok());
            Some(Captured {
                index: i,
                sheet: s,
                ground: Shot::load(&dir.join("ground.png"))?,
                bases: Shot::load(&dir.join("bases.png")),
                after: Shot::load(&dir.join("after.png"))?,
                log,
            })
        })
        .collect()
}
