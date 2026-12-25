// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! Index lists, one list per item: the pixels each stroke covers, and the strokes on
//! each pixel in paint order.

/// Lists of pixel or stroke indices, one list per item.
pub struct Csr {
    pub off: Vec<u32>,
    pub items: Vec<u32>,
}

impl Csr {
    pub fn get(&self, i: usize) -> &[u32] {
        &self.items[self.off[i] as usize..self.off[i + 1] as usize]
    }
}

/// The inverse lists: for each pixel, the strokes covering it, in stroke order.
pub fn by_pixel(foot: &Csr, n: usize) -> Csr {
    let mut off = vec![0u32; n + 1];
    for &i in &foot.items {
        off[i as usize + 1] += 1;
    }
    for i in 0..n {
        off[i + 1] += off[i];
    }
    let mut fill = off.clone();
    let mut items = vec![0u32; foot.items.len()];
    for s in 0..foot.off.len() - 1 {
        for &i in foot.get(s) {
            items[fill[i as usize] as usize] = s as u32;
            fill[i as usize] += 1;
        }
    }
    Csr { off, items }
}

