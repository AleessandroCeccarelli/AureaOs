// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! OpenType-shaped glyph rasterization for compositor-owned UI artwork.
//!
//! Font discovery/loading lives in the sibling font_set module so drawing a
//! label never performs filesystem I/O. Fallback is selected per Unicode
//! grapheme cluster so combining marks are not split across font faces.
//! Rustybuzz shapes contiguous runs; fontdue rasterizes the resulting glyph IDs.
//!
//! Unicode Bidirectional Algorithm resolves paragraph direction and visual
//! run order before Rustybuzz shapes each directional run. The current layer
//! does not yet implement UAX #9 L3 combining-mark reordering or L4 mirroring;
//! RTL support is therefore an internal foundation, not a user-facing feature.
//!
//! #OgniGlifoAlSuoPosto: prima si rispettano i confini Unicode, poi si disegna.

mod animation_schedule;
mod color_emoji;
mod emoji;
mod font_set;
mod terminal;

use std::ops::Range;

use font_set::shared_font_set;
use unicode_bidi::BidiInfo;
use unicode_segmentation::UnicodeSegmentation;

/// Returns whether a grapheme cluster belongs to the emoji presentation path.
///
/// Classification is cluster-aware: variation selectors, keycaps, regional
/// indicators and ZWJ sequences stay together and are never split into
/// monochrome glyph runs merely because their constituent scalars differ.
fn is_emoji_grapheme(grapheme: &str) -> bool {
    // VS15 explicitly requests text presentation, even for characters that
    // also have an emoji presentation in the Unicode data.
    if grapheme.chars().any(|character| character as u32 == 0xFE0E) {
        return false;
    }

    let mut has_emoji_base = false;
    let mut has_joiner_or_selector = false;
    for character in grapheme.chars() {
        let scalar = character as u32;
        has_emoji_base |= matches!(
            scalar,
            0x1F000..=0x1FAFF
                | 0x2600..=0x27BF
                | 0x2300..=0x23FF
                | 0x2B00..=0x2BFF
                | 0x00A9
                | 0x00AE
                | 0x203C
                | 0x2049
                | 0x2122
                | 0x2139
                | 0x3030
                | 0x303D
                | 0x3297
                | 0x3299
                | 0x0030..=0x0039
                | 0x0023
                | 0x002A
        );
        has_joiner_or_selector |= matches!(
            scalar,
            0x200D | 0xFE0E | 0xFE0F | 0x20E3 | 0x1F3FB..=0x1F3FF
        );
    }
    has_emoji_base
        && (has_joiner_or_selector
            || grapheme.chars().any(|c| (c as u32) >= 0x1F000)
            || grapheme.chars().count() > 1)
}

fn font_runs(
    text: &str,
    mut face_index_for: impl FnMut(&str) -> usize,
) -> Vec<(usize, bool, Range<usize>)> {
    let mut runs = Vec::new();
    let mut current: Option<(usize, bool, usize, usize)> = None;

    for (byte_index, grapheme) in text.grapheme_indices(true) {
        let end = byte_index + grapheme.len();
        let face_index = face_index_for(grapheme);
        let emoji = is_emoji_grapheme(grapheme);
        match current {
            Some((current_face, current_emoji, start, _))
                if current_face == face_index && current_emoji == emoji =>
            {
                current = Some((current_face, current_emoji, start, end));
            }
            Some((current_face, current_emoji, start, previous_end)) => {
                runs.push((current_face, current_emoji, start..previous_end));
                current = Some((face_index, emoji, byte_index, end));
            }
            None => {
                current = Some((face_index, emoji, byte_index, end));
            }
        }
    }

    if let Some((face_index, emoji, start, end)) = current {
        runs.push((face_index, emoji, start..end));
    }

    runs
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TextDirection {
    LeftToRight,
    RightToLeft,
}

impl TextDirection {
    fn rustybuzz(self) -> rustybuzz::Direction {
        match self {
            Self::LeftToRight => rustybuzz::Direction::LeftToRight,
            Self::RightToLeft => rustybuzz::Direction::RightToLeft,
        }
    }
}

/// Returns paragraph runs in visual order while retaining logical byte ranges.
fn bidi_visual_runs(text: &str) -> Vec<(Range<usize>, TextDirection)> {
    let bidi = BidiInfo::new(text, None);
    let mut visual = Vec::new();
    for paragraph in &bidi.paragraphs {
        let (_, runs) = bidi.visual_runs(paragraph, paragraph.range.clone());
        for run in runs {
            let direction = if bidi.levels[run.start].is_rtl() {
                TextDirection::RightToLeft
            } else {
                TextDirection::LeftToRight
            };
            visual.push((run, direction));
        }
    }
    visual
}

fn directional_font_runs(
    text: &str,
    direction: TextDirection,
    face_index_for: impl FnMut(&str) -> usize,
) -> Vec<(usize, bool, Range<usize>)> {
    let mut runs = font_runs(text, face_index_for);
    if direction == TextDirection::RightToLeft {
        runs.reverse();
    }
    runs
}

fn blend_glyph(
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

    for row in 0..metrics.height {
        let target_y = glyph_top.saturating_add(row as i32);
        if !(0..canvas_height as i32).contains(&target_y) {
            continue;
        }
        for column in 0..metrics.width {
            let target_x = left.saturating_add(column as i32);
            if !(0..canvas_width as i32).contains(&target_x) {
                continue;
            }

            let alpha = coverage[row * metrics.width + column];
            if alpha == 0 {
                continue;
            }
            let offset = (target_y as usize * canvas_width + target_x as usize) * 4;
            let source_alpha = u16::from(alpha);
            let inverse_alpha = 255_u16 - source_alpha;
            for channel in 0..3 {
                let source = u16::from(color[channel]) * source_alpha / 255;
                let destination = u16::from(pixels[offset + channel]);
                pixels[offset + channel] =
                    (source + destination * inverse_alpha / 255).min(255) as u8;
            }
            let destination_alpha = u16::from(pixels[offset + 3]);
            pixels[offset + 3] =
                (source_alpha + destination_alpha * inverse_alpha / 255).min(255) as u8;
        }
    }
}

/// Rasterizes bidirectional text into an existing transparent RGBA canvas.
/// `origin_x` is the directional start edge: left edge for LTR and right edge for RTL.
pub(crate) fn draw_ui_text(
    pixels: &mut [u8],
    canvas_width: usize,
    canvas_height: usize,
    text: &str,
    origin_x: i32,
    baseline_y: i32,
    pixel_size: f32,
    color: [u8; 3],
) -> Result<(), String> {
    let expected_len = canvas_width
        .checked_mul(canvas_height)
        .and_then(|area| area.checked_mul(4))
        .ok_or_else(|| "Text canvas dimensions overflow".to_owned())?;
    if canvas_width == 0
        || canvas_height == 0
        || canvas_width > i32::MAX as usize
        || canvas_height > i32::MAX as usize
        || pixels.len() != expected_len
    {
        return Err("Text canvas has invalid RGBA dimensions".to_owned());
    }
    if !pixel_size.is_finite() || !(1.0..=256.0).contains(&pixel_size) {
        return Err("Text size is outside the supported range".to_owned());
    }
    if text.is_empty() {
        return Ok(());
    }

    let fonts = shared_font_set()?;

    // #UnaVoltaSola: prepara i face OpenType una volta per etichetta,
    // non a ogni cambio di run o di font durante lo stesso disegno.
    let shaping_faces = (0..fonts.len())
        .map(|index| fonts.face(index).shaping_face())
        .collect::<Result<Vec<_>, _>>()?;

    let mut pen_x = origin_x as f32;
    for (byte_range, direction) in bidi_visual_runs(text) {
        let paragraph_run = &text[byte_range];
        let face_runs = directional_font_runs(paragraph_run, direction, |grapheme| {
            fonts.face_index_for_grapheme(grapheme)
        });
        for (face_index, is_emoji, local_range) in face_runs {
            if is_emoji {
                pen_x = color_emoji::draw_run(
                    pixels,
                    canvas_width,
                    canvas_height,
                    &paragraph_run[local_range],
                    pen_x,
                    baseline_y,
                    pixel_size,
                    direction.rustybuzz(),
                )?;
                if (direction == TextDirection::LeftToRight && pen_x >= canvas_width as f32)
                    || (direction == TextDirection::RightToLeft && pen_x < 0.0)
                {
                    break;
                }
                continue;
            }

            let font = fonts.face(face_index);
            let face = &shaping_faces[face_index];
            let units_per_em = face.units_per_em();
            if units_per_em <= 0 {
                return Err("Font has an invalid units-per-em value".to_owned());
            }
            let scale = pixel_size / units_per_em as f32;
            let mut buffer = rustybuzz::UnicodeBuffer::new();
            buffer.push_str(&paragraph_run[local_range]);
            buffer.set_direction(direction.rustybuzz());
            buffer.guess_segment_properties();
            let shaped = rustybuzz::shape(&face, &[], buffer);
            for (glyph_info, glyph_position) in
                shaped.glyph_infos().iter().zip(shaped.glyph_positions())
            {
                let glyph_index = u16::try_from(glyph_info.glyph_id)
                    .map_err(|_| "Shaper returned a glyph index outside font bounds".to_owned())?;
                let (metrics, coverage) =
                    font.rasterizer().rasterize_indexed(glyph_index, pixel_size);
                let glyph_left = ((pen_x + glyph_position.x_offset as f32 * scale).round() as i32)
                    .saturating_add(metrics.xmin);
                let glyph_baseline = baseline_y
                    .saturating_sub((glyph_position.y_offset as f32 * scale).round() as i32);
                blend_glyph(
                    pixels,
                    canvas_width,
                    canvas_height,
                    &metrics,
                    &coverage,
                    glyph_left,
                    glyph_baseline,
                    color,
                );
                pen_x += glyph_position.x_advance as f32 * scale;
                if !pen_x.is_finite() {
                    return Err("Shaped text advance is not finite".to_owned());
                }
                if (direction == TextDirection::LeftToRight && pen_x >= canvas_width as f32)
                    || (direction == TextDirection::RightToLeft && pen_x < 0.0)
                {
                    break;
                }
            }
        }
        if (direction == TextDirection::LeftToRight && pen_x >= canvas_width as f32)
            || (direction == TextDirection::RightToLeft && pen_x < 0.0)
        {
            break;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn emoji_presentation_selectors_are_respected() {
        assert!(!super::is_emoji_grapheme("©"));
        assert!(super::is_emoji_grapheme("©️"));
        assert!(!super::is_emoji_grapheme("©︎"));
        assert!(super::is_emoji_grapheme("™️"));
    }

    #[test]
    fn keycaps_flags_and_zwj_sequences_are_classified_as_single_emoji_runs() {
        for grapheme in ["1️⃣", "🇮🇹", "👩‍💻", "👨‍👩‍👧‍👦", "👍🏽"]
        {
            assert!(super::is_emoji_grapheme(grapheme), "{grapheme}");
        }
        assert!(!super::is_emoji_grapheme("A"));
        assert!(!super::is_emoji_grapheme("e\u{301}"));
    }

    #[test]
    fn font_runs_keep_combining_sequences_together_and_group_fallback_faces() {
        let text = "Ae\u{301}漢B";
        let runs = super::font_runs(text, |grapheme| if grapheme == "漢" { 1 } else { 0 });

        assert_eq!(
            runs,
            vec![(0, false, 0..4), (1, false, 4..7), (0, false, 7..8)]
        );
        for (_, _, range) in runs {
            assert!(text.is_char_boundary(range.start));
            assert!(text.is_char_boundary(range.end));
        }
    }

    #[test]
    fn font_runs_keep_emoji_zwj_sequences_and_regional_flags_atomic() {
        let text = "A👩‍💻🇮🇹B";
        let mut observed = Vec::new();
        let runs = super::font_runs(text, |grapheme| {
            observed.push(grapheme.to_owned());
            if grapheme == "👩‍💻" || grapheme == "🇮🇹" {
                1
            } else {
                0
            }
        });

        assert_eq!(observed, vec!["A", "👩‍💻", "🇮🇹", "B"]);
        assert_eq!(
            runs,
            vec![(0, false, 0..1), (1, true, 1..20), (0, false, 20..21)]
        );
        for (_, _, range) in runs {
            assert!(text.is_char_boundary(range.start));
            assert!(text.is_char_boundary(range.end));
        }
    }

    #[test]
    fn bidi_resolves_mixed_direction_runs_and_preserves_ltr_order() {
        let mixed = concat!["אבג", " ", "abc"];
        let runs = super::bidi_visual_runs(mixed);
        assert!(
            runs.iter()
                .any(|(_, d)| *d == super::TextDirection::RightToLeft)
        );
        assert!(
            runs.iter()
                .any(|(_, d)| *d == super::TextDirection::LeftToRight)
        );
        let ltr = "AureaOS desktop";
        assert_eq!(
            super::bidi_visual_runs(ltr),
            vec![(0..ltr.len(), super::TextDirection::LeftToRight)]
        );
    }

    #[test]
    fn bidi_runs_preserve_utf8_boundaries_across_paragraphs_and_numbers() {
        let text = concat!["אבג 123", "\n", "AureaOS"];
        let runs = super::bidi_visual_runs(text);
        assert!(runs.len() >= 2);
        for (range, _) in runs {
            assert!(text.is_char_boundary(range.start));
            assert!(text.is_char_boundary(range.end));
            assert!(range.start < range.end);
        }
    }

    #[test]
    fn bidi_empty_input_has_no_visual_runs() {
        assert!(super::bidi_visual_runs("").is_empty());
    }
    #[test]
    fn rtl_fallback_runs_are_visited_in_visual_order() {
        let text = "אב漢";
        let runs = super::directional_font_runs(text, super::TextDirection::RightToLeft, |g| {
            if g == "漢" { 1 } else { 0 }
        });
        assert_eq!(runs, vec![(1, false, 4..7), (0, false, 0..4)]);
    }
    #[test]
    fn empty_text_does_not_require_font_loading() {
        let mut pixels = vec![0; 4];
        assert!(super::draw_ui_text(&mut pixels, 1, 1, "", 0, 1, 12.0, [0; 3]).is_ok());
    }

    #[test]
    fn invalid_canvas_and_size_are_rejected_before_font_loading() {
        let mut pixels = vec![0; 4];
        assert!(super::draw_ui_text(&mut pixels, 0, 1, "A", 0, 1, 12.0, [0; 3]).is_err());
        assert!(super::draw_ui_text(&mut pixels, 1, 1, "A", 0, 1, f32::NAN, [0; 3]).is_err());
        assert!(
            super::draw_ui_text(
                &mut pixels,
                i32::MAX as usize + 1,
                1,
                "A",
                0,
                1,
                12.0,
                [0; 3],
            )
            .is_err()
        );
    }
}

/// Composites one already-decoded animated media into a compositor-owned
/// RGBA canvas and returns the delay until its next frame boundary.
///
/// Decoding and animation ownership stay outside this function: callers
/// submit work to aurea-media's bounded worker, retain the returned
/// AnimatedMedia, and schedule only the returned delay.
pub(crate) fn draw_animated_media(
    emoji: &emoji::AnimatedMedia,
    pixels: &mut [u8],
    canvas_width: usize,
    canvas_height: usize,
    elapsed: std::time::Duration,
    left: i32,
    top: i32,
) -> Result<Option<std::time::Duration>, String> {
    emoji.draw_at(pixels, canvas_width, canvas_height, elapsed, left, top)?;
    Ok(emoji.next_frame_delay(elapsed))
}

/// Composites one FreeType color glyph at its text baseline.
///
/// This stays separate from Rustybuzz/fontdue monochrome shaping so color
/// bitmaps are never accidentally converted to grayscale coverage.
pub(crate) fn draw_color_emoji_glyph(
    pixels: &mut [u8],
    canvas_width: usize,
    canvas_height: usize,
    bitmap: &[u8],
    bitmap_width: usize,
    bitmap_rows: usize,
    pitch: isize,
    bitmap_left: i32,
    bitmap_top: i32,
    baseline_x: i32,
    baseline_y: i32,
) -> Result<(), String> {
    emoji::draw_color_glyph(
        pixels,
        canvas_width,
        canvas_height,
        bitmap,
        bitmap_width,
        bitmap_rows,
        pitch,
        bitmap_left,
        bitmap_top,
        baseline_x,
        baseline_y,
    )
}

/// Compositor-side owner for bounded animated media decoding and playback.
///
/// Call `collect_ready` from the normal compositor dispatch path, then
/// `draw` only for visible emoji. The returned delay is the sole animation
/// redraw deadline; no timer or background rendering thread is created here.
pub(crate) struct AnimatedMediaRenderer {
    cache: emoji::AnimatedMediaCache,
    redraw_schedule: animation_schedule::AnimationRedrawSchedule,
}

impl AnimatedMediaRenderer {
    pub(crate) fn new() -> std::io::Result<Self> {
        Ok(Self {
            cache: emoji::AnimatedMediaCache::new()?,
            redraw_schedule: animation_schedule::AnimationRedrawSchedule::default(),
        })
    }

    pub(crate) fn request(
        &mut self,
        key: impl Into<String>,
        format: aurea_media::AnimationFormat,
        encoded: Vec<u8>,
        limits: aurea_media::DecodeLimits,
    ) -> Result<(), String> {
        self.cache.request(key, format, encoded, limits)
    }

    pub(crate) fn collect_ready(&mut self) {
        self.cache.collect_ready();
    }

    pub(crate) fn draw(
        &mut self,
        key: &str,
        pixels: &mut [u8],
        canvas_width: usize,
        canvas_height: usize,
        elapsed: std::time::Duration,
        left: i32,
        top: i32,
    ) -> Result<Option<std::time::Duration>, String> {
        let delay =
            self.cache
                .draw(key, pixels, canvas_width, canvas_height, elapsed, left, top)?;
        match delay {
            Some(delay) => self
                .redraw_schedule
                .schedule(key, delay, std::time::Instant::now()),
            None => {
                self.redraw_schedule.cancel(key);
            }
        }
        Ok(delay)
    }

    /// Returns the next animation deadline without creating a timer or thread.
    /// The compositor event loop owns waiting and requests a frame when due.
    pub(crate) fn next_redraw_deadline(&self) -> Option<std::time::Instant> {
        self.redraw_schedule.next_deadline()
    }

    /// Removes and returns animation keys whose frame deadlines have elapsed.
    /// Callers should request a frame only when at least one key is visible.
    pub(crate) fn take_due_redraws(&mut self, now: std::time::Instant) -> Vec<String> {
        self.redraw_schedule.take_due(now)
    }

    pub(crate) fn remove(&mut self, key: &str) {
        self.cache.remove(key);
        self.redraw_schedule.cancel(key);
    }

    /// Pauses redraw scheduling while retaining decoded frames for a hidden surface.
    ///
    /// Showing the surface again does not autoplay by itself: its next visible
    /// draw call registers a fresh deadline from the current playback clock.
    pub(crate) fn set_visible(&mut self, key: &str, visible: bool) {
        if !visible {
            self.redraw_schedule.cancel(key);
        }
    }

    pub(crate) fn active_len(&self) -> usize {
        self.cache.active_len()
    }
}

/// Rasterizes one terminal snapshot into a transparent RGBA canvas.
/// Source Code Pro supplies fixed-cell text; Noto Color Emoji remains on its
/// dedicated FreeType color-glyph path.
pub(crate) use terminal::draw_terminal_snapshot;
