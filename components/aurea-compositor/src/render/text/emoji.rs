// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Color-glyph bitmap compositing for the compositor text pipeline.
//!
//! FreeType exposes embedded color glyphs as premultiplied BGRA bitmaps.
//! This module owns format conversion and clipping so the future FreeType
//! adapter does not leak bitmap details into ordinary text shaping.
//!
//! #ColoriVeri: un'emoji non è una lettera da dipingere di grigio.

/// Composites a premultiplied BGRA bitmap into a premultiplied RGBA canvas.
///
/// pitch is the signed byte distance between source rows. A negative pitch
/// means the source rows are stored bottom-up. left and top locate the first
/// visual source pixel on the destination canvas.
///
/// The function rejects malformed source layouts before touching the canvas.
pub(super) fn blend_bgra_bitmap(
    destination: &mut [u8],
    canvas_width: usize,
    canvas_height: usize,
    source: &[u8],
    source_width: usize,
    source_height: usize,
    pitch: isize,
    left: i32,
    top: i32,
) -> Result<(), String> {
    let canvas_len = canvas_width
        .checked_mul(canvas_height)
        .and_then(|area| area.checked_mul(4))
        .ok_or_else(|| "Emoji canvas dimensions overflow".to_owned())?;
    if canvas_width == 0
        || canvas_height == 0
        || canvas_width > i32::MAX as usize
        || canvas_height > i32::MAX as usize
        || destination.len() != canvas_len
    {
        return Err("Emoji canvas has invalid RGBA dimensions".to_owned());
    }
    if source_width == 0 || source_height == 0 {
        return Ok(());
    }

    let row_bytes = source_width
        .checked_mul(4)
        .ok_or_else(|| "Emoji bitmap row size overflow".to_owned())?;
    let stride = pitch
        .checked_abs()
        .ok_or_else(|| "Emoji bitmap pitch is invalid".to_owned())? as usize;
    if stride < row_bytes {
        return Err("Emoji bitmap pitch is smaller than its pixel row".to_owned());
    }
    let required_len = stride
        .checked_mul(source_height)
        .ok_or_else(|| "Emoji bitmap dimensions overflow".to_owned())?;
    if source.len() < required_len {
        return Err("Emoji bitmap buffer is truncated".to_owned());
    }

    for source_y in 0..source_height {
        let visual_y = if pitch < 0 {
            source_height - 1 - source_y
        } else {
            source_y
        };
        let target_y = top.saturating_add(visual_y as i32);
        if !(0..canvas_height as i32).contains(&target_y) {
            continue;
        }
        let source_row = source_y * stride;
        for source_x in 0..source_width {
            let target_x = left.saturating_add(source_x as i32);
            if !(0..canvas_width as i32).contains(&target_x) {
                continue;
            }

            let source_offset = source_row + source_x * 4;
            let blue = u16::from(source[source_offset]);
            let green = u16::from(source[source_offset + 1]);
            let red = u16::from(source[source_offset + 2]);
            let alpha = u16::from(source[source_offset + 3]);
            if alpha == 0 {
                continue;
            }

            let destination_offset =
                (target_y as usize * canvas_width + target_x as usize) * 4;
            let inverse_alpha = 255 - alpha;
            for (channel, source_channel) in [(0, red), (1, green), (2, blue)] {
                let destination_channel =
                    u16::from(destination[destination_offset + channel]);
                destination[destination_offset + channel] = (source_channel
                    + destination_channel * inverse_alpha / 255)
                    .min(255) as u8;
            }
            let destination_alpha =
                u16::from(destination[destination_offset + 3]);
            destination[destination_offset + 3] = (alpha
                + destination_alpha * inverse_alpha / 255)
                .min(255) as u8;
        }
    }

    Ok(())
}
