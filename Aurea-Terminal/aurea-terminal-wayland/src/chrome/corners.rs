// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal window chrome
// Copyright (C) 2026 Alessandro Ceccarelli

//! Transparent rounded window corners on a finished ARGB8888 frame.

/// Make the four corners of the `width` x `height` frame transparent outside
/// a circle of `radius` device pixels. Pixels are premultiplied, so the edge
/// is anti-aliased by scaling all four channels.
pub fn round_corners(bytes: &mut [u8], (width, height): (u32, u32), radius: u32) {
    let radius = radius.min(width / 2).min(height / 2);
    if radius == 0 || bytes.len() < (width * height * 4) as usize {
        return;
    }
    let r = radius as f32;
    for dy in 0..radius {
        for dx in 0..radius {
            // Distance of the pixel centre from the corner circle's centre.
            let (cx, cy) = (dx as f32 + 0.5 - r, dy as f32 + 0.5 - r);
            let coverage = (r - (cx * cx + cy * cy).sqrt() + 0.5).clamp(0.0, 1.0);
            if coverage >= 1.0 {
                continue;
            }
            for (x, y) in [
                (dx, dy),
                (width - 1 - dx, dy),
                (dx, height - 1 - dy),
                (width - 1 - dx, height - 1 - dy),
            ] {
                let offset = ((y * width + x) * 4) as usize;
                for channel in &mut bytes[offset..offset + 4] {
                    *channel = (f32::from(*channel) * coverage).round() as u8;
                }
            }
        }
    }
}

#[cfg(test)]
#[path = "../../tests/unit/chrome_corners_tests.rs"]
mod tests;
