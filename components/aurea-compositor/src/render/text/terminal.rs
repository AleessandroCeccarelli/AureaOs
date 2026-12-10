// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Fixed-cell terminal glyph rasterization and cell compositing.

use aurea_terminal_screen::{
    CellWidth, ResolvedCellStyle, SearchResults, SelectionPoint, TerminalPalette,
    TerminalRenderLayout, TerminalRenderSnapshot, TerminalRgba, TerminalSelection, UnderlineStyle,
};
use fontdue::{Font, FontSettings};
use std::{
    fs,
    sync::{Arc, OnceLock},
};

const REGULAR_FONT: &str = "/usr/share/fonts/aureaos/source-code-pro/SourceCodePro-Regular.ttf";
const BOLD_FONT: &str = "/usr/share/fonts/aureaos/source-code-pro/SourceCodePro-Bold.ttf";

struct TerminalFont {
    bytes: Arc<[u8]>,
    rasterizer: Font,
}
struct TerminalFonts {
    regular: TerminalFont,
    bold: TerminalFont,
}

fn load_font(path: &str) -> Result<TerminalFont, String> {
    let bytes =
        fs::read(path).map_err(|error| format!("Unable to read terminal font {path}: {error}"))?;
    let rasterizer = Font::from_bytes(bytes.clone(), FontSettings::default())
        .map_err(|error| format!("Unable to parse terminal font {path}: {error:?}"))?;
    Ok(TerminalFont {
        bytes: Arc::from(bytes),
        rasterizer,
    })
}

static TERMINAL_FONTS: OnceLock<Result<TerminalFonts, String>> = OnceLock::new();
fn fonts() -> Result<&'static TerminalFonts, String> {
    TERMINAL_FONTS
        .get_or_init(|| {
            Ok(TerminalFonts {
                regular: load_font(REGULAR_FONT)?,
                bold: load_font(BOLD_FONT)?,
            })
        })
        .as_ref()
        .map_err(Clone::clone)
}

fn blend_rgba(
    destination: &mut [u8],
    width: usize,
    height: usize,
    rect: aurea_terminal_screen::TerminalPixelRect,
    color: TerminalRgba,
) {
    let alpha = u16::from(color.alpha);
    if alpha == 0 {
        return;
    }
    let right = (i64::from(rect.x) + i64::from(rect.width)).clamp(0, width as i64) as i32;
    let bottom = (i64::from(rect.y) + i64::from(rect.height)).clamp(0, height as i64) as i32;
    let left = rect.x.max(0).min(width as i32);
    let top = rect.y.max(0).min(height as i32);
    for y in top..bottom {
        for x in left..right {
            let offset = (y as usize * width + x as usize) * 4;
            let inverse = 255 - alpha;
            for (channel, source) in [color.red, color.green, color.blue].into_iter().enumerate() {
                let value = u16::from(source) * alpha / 255;
                destination[offset + channel] = (value
                    + u16::from(destination[offset + channel]) * inverse / 255)
                    .min(255) as u8;
            }
            destination[offset + 3] =
                (alpha + u16::from(destination[offset + 3]) * inverse / 255).min(255) as u8;
        }
    }
}

fn draw_decoration(
    pixels: &mut [u8],
    width: usize,
    height: usize,
    rect: aurea_terminal_screen::TerminalPixelRect,
    style: ResolvedCellStyle,
) {
    let color = style.foreground;
    let y = rect
        .y
        .saturating_add((rect.height as i32).saturating_sub(2).max(0));
    if style.underline != UnderlineStyle::None {
        let thickness = if style.underline == UnderlineStyle::Double {
            2
        } else {
            1
        };
        for offset in 0..thickness {
            blend_rgba(
                pixels,
                width,
                height,
                aurea_terminal_screen::TerminalPixelRect {
                    x: rect.x,
                    y: y.saturating_sub(offset),
                    width: rect.width,
                    height: 1,
                },
                color,
            );
        }
    }
    if style.strike {
        let strike_y = rect.y.saturating_add((rect.height / 2) as i32);
        blend_rgba(
            pixels,
            width,
            height,
            aurea_terminal_screen::TerminalPixelRect {
                x: rect.x,
                y: strike_y,
                width: rect.width,
                height: 1,
            },
            color,
        );
    }
}

/// Blends a glyph with a restrained synthetic oblique transform.
fn blend_slanted_glyph(
    pixels: &mut [u8],
    canvas_width: usize,
    canvas_height: usize,
    metrics: &fontdue::Metrics,
    coverage: &[u8],
    left: i32,
    baseline: i32,
    color: [u8; 3],
) {
    let glyph_top = baseline
        .saturating_sub(metrics.ymin)
        .saturating_sub(metrics.height as i32);
    let slant = (metrics.height as f32 * 0.18).round() as i32;

    for row in 0..metrics.height {
        let target_y = glyph_top.saturating_add(row as i32);
        if !(0..canvas_height as i32).contains(&target_y) {
            continue;
        }
        let row_shift = (slant as f32
            * (metrics.height.saturating_sub(row) as f32 / metrics.height.max(1) as f32))
            .round() as i32;
        for column in 0..metrics.width {
            let target_x = left.saturating_add(column as i32).saturating_add(row_shift);
            if !(0..canvas_width as i32).contains(&target_x) {
                continue;
            }
            let alpha = u16::from(coverage[row * metrics.width + column]);
            if alpha == 0 {
                continue;
            }
            let offset = (target_y as usize * canvas_width + target_x as usize) * 4;
            let inverse = 255 - alpha;
            for channel in 0..3 {
                let source = u16::from(color[channel]) * alpha / 255;
                pixels[offset + channel] =
                    (source + u16::from(pixels[offset + channel]) * inverse / 255).min(255) as u8;
            }
            pixels[offset + 3] =
                (alpha + u16::from(pixels[offset + 3]) * inverse / 255).min(255) as u8;
        }
    }
}

fn draw_text_grapheme(
    pixels: &mut [u8],
    canvas_width: usize,
    canvas_height: usize,
    text: &str,
    rect: aurea_terminal_screen::TerminalPixelRect,
    baseline: i32,
    pixel_size: f32,
    style: ResolvedCellStyle,
) -> Result<(), String> {
    if text.is_empty() || style.hidden {
        return Ok(());
    }
    if super::is_emoji_grapheme(text) {
        let origin = rect.x as f32 + rect.width as f32 / 2.0 - pixel_size / 2.0;
        super::color_emoji::draw_run(
            pixels,
            canvas_width,
            canvas_height,
            text,
            origin,
            baseline,
            pixel_size,
            rustybuzz::Direction::LeftToRight,
        )?;
        return Ok(());
    }
    let font = fonts()?;
    let selected = if style.bold {
        &font.bold
    } else {
        &font.regular
    };
    let face = rustybuzz::Face::from_slice(&selected.bytes, 0)
        .ok_or_else(|| "Unable to create Source Code Pro shaping face".to_owned())?;
    let units_per_em = face.units_per_em();
    if units_per_em == 0 {
        return Err("Source Code Pro has invalid units-per-em".to_owned());
    }
    let scale = pixel_size / units_per_em as f32;
    let mut buffer = rustybuzz::UnicodeBuffer::new();
    buffer.push_str(text);
    buffer.guess_segment_properties();
    let shaped = rustybuzz::shape(&face, &[], buffer);
    let advance = shaped
        .glyph_positions()
        .iter()
        .map(|position| position.x_advance as f32 * scale)
        .sum::<f32>();
    let mut pen_x = rect.x as f32 + ((rect.width as f32 - advance) / 2.0).max(0.0);
    for (info, position) in shaped.glyph_infos().iter().zip(shaped.glyph_positions()) {
        let glyph = u16::try_from(info.glyph_id)
            .map_err(|_| "Terminal glyph index exceeds font bounds".to_owned())?;
        let (metrics, coverage) = selected.rasterizer.rasterize_indexed(glyph, pixel_size);
        let left = (pen_x + position.x_offset as f32 * scale).round() as i32 + metrics.xmin;
        let glyph_baseline =
            baseline.saturating_sub((position.y_offset as f32 * scale).round() as i32);
        let coverage = if style.foreground.alpha == 255 {
            coverage
        } else {
            coverage
                .into_iter()
                .map(|value| (u16::from(value) * u16::from(style.foreground.alpha) / 255) as u8)
                .collect()
        };
        let color = [
            style.foreground.red,
            style.foreground.green,
            style.foreground.blue,
        ];
        if style.italic {
            blend_slanted_glyph(
                pixels,
                canvas_width,
                canvas_height,
                &metrics,
                &coverage,
                left,
                glyph_baseline,
                color,
            );
        } else {
            super::blend_glyph(
                pixels,
                canvas_width,
                canvas_height,
                &metrics,
                &coverage,
                left,
                glyph_baseline,
                color,
            );
        }
        pen_x += position.x_advance as f32 * scale;
    }
    Ok(())
}

/// Draws cell backgrounds, Source Code Pro glyphs, Noto Color Emoji and decorations.
/// The caller owns canvas allocation and later uploads this RGBA buffer to GLES.
pub(crate) fn draw_terminal_snapshot(
    pixels: &mut [u8],
    canvas_width: usize,
    canvas_height: usize,
    snapshot: &TerminalRenderSnapshot,
    layout: &TerminalRenderLayout,
    palette: &TerminalPalette,
    font_size: f32,
    selection: Option<TerminalSelection>,
    search: Option<&SearchResults>,
) -> Result<(), String> {
    let expected = canvas_width
        .checked_mul(canvas_height)
        .and_then(|area| area.checked_mul(4))
        .ok_or_else(|| "Terminal canvas dimensions overflow".to_owned())?;
    if canvas_width == 0
        || canvas_height == 0
        || canvas_width > i32::MAX as usize
        || canvas_height > i32::MAX as usize
        || pixels.len() != expected
    {
        return Err("Terminal canvas has invalid RGBA dimensions".to_owned());
    }
    if !font_size.is_finite() || !(1.0..=256.0).contains(&font_size) {
        return Err("Terminal font size is outside the supported range".to_owned());
    }
    for placement in layout.placements() {
        let Some(row) = snapshot.row(placement.history_row) else {
            continue;
        };
        let Some(cell) = row.cells().get(placement.column) else {
            continue;
        };
        if cell.width == CellWidth::Continuation {
            continue;
        }
        let mut style = palette.resolve_style(cell.attributes);
        let selected = selection.is_some_and(|selection| {
            if row.is_history() {
                return false;
            }
            let local_row = placement
                .history_row
                .saturating_sub(snapshot.history_rows());
            let normalize = |point: SelectionPoint| {
                (
                    point.row.min(snapshot.visible_rows().saturating_sub(1)),
                    point.column.min(snapshot.columns().saturating_sub(1)),
                )
            };
            let anchor = normalize(selection.anchor());
            let extent = normalize(selection.extent());
            let (start, end) = if anchor <= extent {
                (anchor, extent)
            } else {
                (extent, anchor)
            };
            (local_row, placement.column) >= start && (local_row, placement.column) <= end
        });
        let search_highlight = search.and_then(|results| {
            results.matches().iter().enumerate().find(|(_, found)| {
                found.start.row == placement.history_row
                    && placement.column >= found.start.column.min(found.end.column)
                    && placement.column <= found.start.column.max(found.end.column)
            })
        });
        if let Some((index, _)) = search_highlight {
            let is_current = search.is_some_and(|results| results.current_index() == Some(index));
            style.background = if is_current {
                TerminalRgba::rgb(245, 176, 65).with_alpha(190)
            } else {
                TerminalRgba::rgb(245, 176, 65).with_alpha(88)
            };
            style.foreground = TerminalRgba::rgb(28, 30, 36);
        }
        if selected {
            style.foreground = palette.selection_foreground;
            style.background = palette.selection_background;
        }
        blend_rgba(
            pixels,
            canvas_width,
            canvas_height,
            placement.bounds,
            style.background,
        );
        draw_text_grapheme(
            pixels,
            canvas_width,
            canvas_height,
            &cell.text,
            placement.bounds,
            placement.baseline_y,
            font_size,
            style,
        )?;
        draw_decoration(pixels, canvas_width, canvas_height, placement.bounds, style);
        if placement.is_cursor {
            let cursor = palette.cursor;
            let thickness = (placement.bounds.width / 8).clamp(1, 2);
            blend_rgba(
                pixels,
                canvas_width,
                canvas_height,
                aurea_terminal_screen::TerminalPixelRect {
                    x: placement.bounds.x,
                    y: placement.bounds.y,
                    width: placement.bounds.width,
                    height: thickness,
                },
                cursor,
            );
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_invalid_canvas_before_touching_pixels() {
        let mut pixels = vec![0; 4];
        let result = draw_terminal_snapshot(
            &mut pixels,
            0,
            1,
            &aurea_terminal_screen::TerminalScreen::new(1, 1, 0)
                .unwrap()
                .render_snapshot(),
            &TerminalRenderLayout::new(
                &aurea_terminal_screen::TerminalScreen::new(1, 1, 0)
                    .unwrap()
                    .render_snapshot(),
                &aurea_terminal_screen::TerminalViewport::new(),
                aurea_terminal_screen::TerminalCellMetrics::new(8.0, 16.0, 12.0).unwrap(),
                0,
                0,
                8,
                16,
            )
            .unwrap(),
            &TerminalPalette::default(),
            14.0,
            None,
            None,
        );
        assert!(result.is_err());
        assert_eq!(pixels, vec![0; 4]);
    }
    #[test]
    fn synthetic_italic_transform_preserves_canvas_bounds() {
        let metrics = fontdue::Metrics {
            xmin: 0,
            ymin: 0,
            width: 2,
            height: 2,
            advance_width: 2.0,
            advance_height: 0.0,
            bounds: fontdue::OutlineBounds {
                xmin: 0.0,
                ymin: 0.0,
                width: 2.0,
                height: 2.0,
            },
        };
        let mut pixels = vec![0; 4 * 4 * 4];
        blend_slanted_glyph(
            &mut pixels,
            4,
            4,
            &metrics,
            &[255, 255, 255, 255],
            0,
            2,
            [255, 255, 255],
        );
        assert!(pixels.as_chunks::<4>().0.iter().any(|pixel| pixel[3] > 0));
        assert_eq!(pixels.len(), 64);
    }

    #[test]
    fn resolves_source_code_pro_files_as_distinct_weights() {
        assert_ne!(REGULAR_FONT, BOLD_FONT);
        assert!(REGULAR_FONT.ends_with("SourceCodePro-Regular.ttf"));
        assert!(BOLD_FONT.ends_with("SourceCodePro-Bold.ttf"));
    }
}
