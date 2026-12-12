// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! FreeType-backed color glyph shaping and rasterization for Noto Color Emoji.
//!
//! Rustybuzz performs OpenType shaping so variation selectors, regional
//! indicators and ZWJ sequences are resolved as font glyphs. FreeType loads
//! the resulting glyph IDs with FT_LOAD_COLOR and preserves embedded BGRA
//! pixels for the compositor's premultiplied-alpha compositor.

use std::{
    cell::RefCell,
    fs,
    path::Path,
    sync::{Arc, OnceLock},
};

use freetype::{Library, bitmap::PixelMode, face::LoadFlag};

const COLOR_EMOJI_FONT: &str = "/usr/share/fonts/aureaos/noto-color-emoji/NotoColorEmoji.ttf";

static FONT_BYTES: OnceLock<Result<Arc<[u8]>, String>> = OnceLock::new();

fn font_bytes() -> Result<&'static Arc<[u8]>, String> {
    FONT_BYTES
        .get_or_init(|| {
            fs::read(Path::new(COLOR_EMOJI_FONT))
                .map(Arc::from)
                .map_err(|error| {
                    format!("Unable to read AureaOS color emoji font {COLOR_EMOJI_FONT}: {error}")
                })
        })
        .as_ref()
        .map_err(Clone::clone)
}

// Face must be dropped before its Library. Field declaration order is
// intentional: Rust drops fields in declaration order.
struct ColorEmojiFace {
    face: freetype::Face,
    _library: Library,
}

impl ColorEmojiFace {
    fn new() -> Result<Self, String> {
        let library =
            Library::init().map_err(|error| format!("Unable to initialize FreeType: {error}"))?;
        let face = library
            .new_face(COLOR_EMOJI_FONT, 0)
            .map_err(|error| format!("Unable to open Noto Color Emoji: {error}"))?;
        Ok(Self {
            face,
            _library: library,
        })
    }
}

thread_local! {
    // FreeType faces are thread-affine; keep one face per compositor worker
    // instead of sharing raw FreeType handles across rendering threads.
    static COLOR_FACE: RefCell<Option<ColorEmojiFace>> = const { RefCell::new(None) };
}

/// Resolves the integer FreeType strike size and matching font-unit scale.
///
/// FreeType receives an integer pixel height. Shaping advances must use that
/// same effective size rather than the original fractional request, otherwise
/// fractional UI scales can drift from the rasterized bitmap.
fn effective_pixel_size(pixel_size: f32) -> Result<(u32, f32), String> {
    if !pixel_size.is_finite() || !(1.0..=256.0).contains(&pixel_size) {
        return Err("Color emoji size is outside the supported range".to_owned());
    }
    let pixel_height = pixel_size.ceil() as u32;
    Ok((pixel_height, pixel_height as f32))
}

/// Shapes and draws one complete emoji run. Returns the final horizontal pen.
#[expect(
    clippy::too_many_arguments,
    reason = "This low-level raster path keeps canvas dimensions, shaping inputs and baseline coordinates explicit without allocating wrapper objects in the text hot path."
)]
pub(super) fn draw_run(
    destination: &mut [u8],
    canvas_width: usize,
    canvas_height: usize,
    text: &str,
    origin_x: f32,
    baseline_y: i32,
    pixel_size: f32,
    direction: rustybuzz::Direction,
) -> Result<f32, String> {
    if text.is_empty() {
        return Ok(origin_x);
    }
    let (pixel_height, effective_size) = effective_pixel_size(pixel_size)?;

    let bytes = font_bytes()?;
    let shaping_face = rustybuzz::Face::from_slice(bytes, 0)
        .ok_or_else(|| "Unable to create Noto Color Emoji shaping face".to_owned())?;
    let units_per_em = shaping_face.units_per_em();
    if units_per_em == 0 {
        return Err("Noto Color Emoji has an invalid units-per-em value".to_owned());
    }
    let scale = effective_size / units_per_em as f32;

    let mut buffer = rustybuzz::UnicodeBuffer::new();
    buffer.push_str(text);
    buffer.set_direction(direction);
    buffer.guess_segment_properties();
    let shaped = rustybuzz::shape(&shaping_face, &[], buffer);

    COLOR_FACE.with(|cell| {
        let mut cached = cell
            .try_borrow_mut()
            .map_err(|_| "Color emoji renderer is already borrowed".to_owned())?;
        if cached.is_none() {
            *cached = Some(ColorEmojiFace::new()?);
        }
        let renderer = cached
            .as_mut()
            .ok_or_else(|| "Color emoji renderer initialization failed".to_owned())?;
        renderer
            .face
            .set_pixel_sizes(0, pixel_height)
            .map_err(|error| format!("Unable to size Noto Color Emoji: {error}"))?;

        let mut pen_x = origin_x;
        for (info, position) in shaped.glyph_infos().iter().zip(shaped.glyph_positions()) {
            let glyph_id = info.glyph_id;
            renderer
                .face
                .load_glyph(glyph_id, LoadFlag::COLOR | LoadFlag::RENDER)
                .map_err(|error| format!("Unable to load color emoji glyph {glyph_id}: {error}"))?;

            let slot = renderer.face.glyph();
            let bitmap = slot.bitmap();
            if bitmap.width() > 0 && bitmap.rows() > 0 {
                if bitmap.pixel_mode().map_err(|error| error.to_string())? != PixelMode::Bgra {
                    return Err(format!(
                        "Noto Color Emoji glyph {glyph_id} did not produce a BGRA bitmap"
                    ));
                }
                super::draw_color_emoji_glyph(
                    destination,
                    canvas_width,
                    canvas_height,
                    bitmap.buffer(),
                    bitmap.width() as usize,
                    bitmap.rows() as usize,
                    bitmap.pitch() as isize,
                    slot.bitmap_left(),
                    slot.bitmap_top(),
                    (pen_x + position.x_offset as f32 * scale).round() as i32,
                    baseline_y.saturating_sub((position.y_offset as f32 * scale).round() as i32),
                )?;
            }
            pen_x += position.x_advance as f32 * scale;
            if !pen_x.is_finite() {
                return Err("Color emoji shaped advance is not finite".to_owned());
            }
        }
        Ok(pen_x)
    })
}

#[cfg(test)]
mod tests {
    use super::effective_pixel_size;

    #[test]
    fn fractional_emoji_size_uses_the_same_integer_strike_and_advance_scale() {
        assert_eq!(effective_pixel_size(16.1).unwrap(), (17, 17.0));
        assert_eq!(effective_pixel_size(16.0).unwrap(), (16, 16.0));
    }

    #[test]
    fn emoji_size_rejects_non_finite_and_out_of_range_values() {
        for size in [f32::NAN, f32::INFINITY, 0.0, 0.99, 256.01] {
            assert!(effective_pixel_size(size).is_err(), "{size}");
        }
    }

    #[test]
    fn maximum_emoji_size_is_supported() {
        assert_eq!(effective_pixel_size(256.0).unwrap(), (256, 256.0));
    }
}
