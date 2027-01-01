// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — UI Paint
// Copyright (C) 2026 Alessandro Ceccarelli

use std::path::PathBuf;

/// A TrueType font file from the machine, for tests that need real glyphs.
/// `None` (and the test is skipped with a message) when there is none.
pub fn system_font() -> Option<Vec<u8>> {
    let candidates = [
        "/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
        "/usr/share/fonts/liberation-sans/LiberationSans-Regular.ttf",
        "/usr/share/fonts/dejavu-sans-fonts/DejaVuSans.ttf",
        "/usr/share/fonts/truetype/noto/NotoSans-Regular.ttf",
    ];
    for path in candidates {
        if let Ok(bytes) = std::fs::read(PathBuf::from(path)) {
            return Some(bytes);
        }
    }
    eprintln!("skipped: no TrueType font found on this machine");
    None
}

/// A transparent buffer of `width` x `height` device pixels.
pub fn blank(width: u32, height: u32) -> Vec<u8> {
    vec![0; (width * height * 4) as usize]
}

/// The pixel at (`x`, `y`) as B, G, R, A.
pub fn pixel(buffer: &[u8], width: u32, x: u32, y: u32) -> [u8; 4] {
    let at = ((y * width + x) * 4) as usize;
    buffer[at..at + 4].try_into().unwrap()
}
