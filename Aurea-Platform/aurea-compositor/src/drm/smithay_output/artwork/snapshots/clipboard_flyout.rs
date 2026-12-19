// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Raster snapshots for the Launcher clipboard-history flyout.
//!
//! Geometry comes from `desktop_interaction::clipboard_history_layout`, the
//! same module pointer input uses, so drawing and hit testing cannot drift.

use aurea_desktop_api::desktop::DockPresentationRect;
use aurea_desktop_api::desktop_interaction::clipboard_history_layout as layout;
use aurea_desktop_api::desktop_interaction::{
    ClipboardHistoryPanelSnapshot, ClipboardPanelHighlight,
};

use aurea_human_interfaces::localization::ClipboardHistoryText;

use super::*;

/// Raster density relative to logical pixels.
pub(crate) const FLYOUT_RASTER_SCALE: usize = 2;

struct Canvas {
    pixels: Vec<u8>,
    width: usize,
    height: usize,
}

impl Canvas {
    fn fill_round(&mut self, rect: DockPresentationRect, radius: f32, color: [u8; 4]) {
        let s = FLYOUT_RASTER_SCALE as f32;
        let (l, t) = ((rect.x * s) as i32, (rect.y * s) as i32);
        let (r, b) = (
            ((rect.x + rect.width) * s) as i32,
            ((rect.y + rect.height) * s) as i32,
        );
        let radius = (radius * s)
            .min(((r - l) / 2) as f32)
            .min(((b - t) / 2) as f32);
        for y in t.max(0)..b.min(self.height as i32) {
            for x in l.max(0)..r.min(self.width as i32) {
                let dx = (l as f32 + radius - x as f32 - 0.5)
                    .max(x as f32 + 0.5 - (r as f32 - radius))
                    .max(0.0);
                let dy = (t as f32 + radius - y as f32 - 0.5)
                    .max(y as f32 + 0.5 - (b as f32 - radius))
                    .max(0.0);
                if dx * dx + dy * dy <= radius * radius {
                    let o = (y as usize * self.width + x as usize) * 4;
                    self.pixels[o..o + 4].copy_from_slice(&color);
                }
            }
        }
    }

    fn text(
        &mut self,
        text: &str,
        x: f32,
        baseline: f32,
        size: f32,
        color: [u8; 3],
    ) -> Result<(), String> {
        let s = FLYOUT_RASTER_SCALE as f32;
        draw_ui_text(
            &mut self.pixels,
            self.width,
            self.height,
            text,
            (x * s) as i32,
            (baseline * s) as i32,
            size * s,
            color,
        )
    }
}

/// Greedy word wrap on character counts, at most `lines` lines.
fn wrap(text: &str, max: usize, lines: usize) -> Vec<String> {
    // Wide (CJK) glyphs take about twice the width of Latin ones.
    let max = if text.chars().any(|c| c >= '\u{2E80}') {
        max / 2
    } else {
        max
    };
    let mut out: Vec<String> = Vec::new();
    let mut current = String::new();
    let words = text.split_whitespace().flat_map(|word| {
        word.chars()
            .collect::<Vec<_>>()
            .chunks(max.max(1))
            .map(|chunk| chunk.iter().collect::<String>())
            .collect::<Vec<_>>()
    });
    for word in words {
        let word = word.as_str();
        let joined = current.chars().count() + 1 + word.chars().count();
        if !current.is_empty() && joined > max {
            out.push(std::mem::take(&mut current));
        }
        if !current.is_empty() {
            current.push(' ');
        }
        current.push_str(word);
    }
    if !current.is_empty() {
        out.push(current);
    }
    if out.len() > lines {
        out.truncate(lines);
        if let Some(last) = out.last_mut() {
            *last = truncate(last, max.saturating_sub(1));
        }
    }
    out
}

fn truncate(text: &str, max: usize) -> String {
    let mut out: String = text.chars().take(max).collect();
    if text.chars().count() > max {
        out.push('…');
    }
    out
}

/// Header, entries and call-to-action of the flyout at 2x density. The panel
/// material and the Fluent icons are separate elements drawn beneath/above it.
pub(crate) fn clipboard_flyout_content_snapshot(
    theme: DesktopTheme,
    locale: Locale,
    size: (f32, f32),
    snapshot: &ClipboardHistoryPanelSnapshot,
) -> Result<ShmBufferSnapshot, String> {
    let width = (size.0 as usize) * FLYOUT_RASTER_SCALE;
    let height = (size.1 as usize) * FLYOUT_RASTER_SCALE;
    let mut canvas = Canvas {
        pixels: vec![0; width * height * 4],
        width,
        height,
    };
    let flyout = DockPresentationRect {
        x: 0.0,
        y: 0.0,
        width: size.0,
        height: size.1,
    };
    let field = semantic_rgba(theme, SemanticColorRole::ElevatedSurface);
    let border = semantic_rgba(theme, SemanticColorRole::SubtleBorder);
    let primary = semantic_rgb(theme, SemanticColorRole::PrimaryText);
    let secondary = semantic_rgb(theme, SemanticColorRole::SecondaryText);
    let accent = semantic_rgba(theme, SemanticColorRole::PrimaryAccent);
    let lit = [accent[0], accent[1], accent[2], 64];
    let tint = |active: bool| if active { lit } else { field };
    let text = ClipboardHistoryText::TurnedOff.resolve(locale);

    canvas.text(
        ClipboardHistoryText::Title.resolve(locale),
        16.0,
        30.0,
        15.0,
        primary,
    )?;
    if snapshot.enabled {
        canvas.fill_round(
            layout::clear_rect(flyout),
            6.0,
            tint(snapshot.highlight == Some(ClipboardPanelHighlight::Clear)),
        );
    }
    canvas.fill_round(
        DockPresentationRect {
            x: 12.0,
            y: 47.0,
            width: size.0 - 24.0,
            height: 1.0,
        },
        0.0,
        border,
    );

    if !snapshot.enabled {
        canvas.text(&truncate(text, 46), 16.0, 82.0, 12.0, secondary)?;
        canvas.text(
            &truncate(&text.chars().skip(46).collect::<String>(), 46),
            16.0,
            100.0,
            12.0,
            secondary,
        )?;
        let button = DockPresentationRect {
            x: 16.0,
            y: 120.0,
            width: size.0 - 32.0,
            height: 36.0,
        };
        canvas.fill_round(
            button,
            6.0,
            tint(snapshot.highlight == Some(ClipboardPanelHighlight::Enable)),
        );
        canvas.text(
            ClipboardHistoryText::TurnOn.resolve(locale),
            32.0,
            143.0,
            13.0,
            primary,
        )?;
    } else if snapshot.entries.is_empty() {
        for (line, text) in wrap(ClipboardHistoryText::Empty.resolve(locale), 40, 3)
            .iter()
            .enumerate()
        {
            canvas.text(text, 16.0, 76.0 + line as f32 * 17.0, 12.0, secondary)?;
        }
    } else {
        for (index, entry) in snapshot.entries.iter().enumerate() {
            let Some(row) = layout::row_rect(flyout, index) else {
                break;
            };
            canvas.fill_round(
                row,
                6.0,
                tint(snapshot.highlight == Some(ClipboardPanelHighlight::Row(index))),
            );
            canvas.text(
                &truncate(&entry.preview, 38),
                row.x + 12.0,
                row.y + 31.0,
                13.0,
                primary,
            )?;
        }
    }
    ShmBufferSnapshot::from_rgba8(width as u32, height as u32, canvas.pixels)
        .map_err(|error| format!("AureaOS clipboard flyout snapshot is invalid: {error}"))
}

/// Rounded tile behind a flyout icon button (toggle and clear).
pub(crate) fn clipboard_button_tile_snapshot(
    theme: DesktopTheme,
    active: bool,
) -> Result<ShmBufferSnapshot, String> {
    const SIZE: usize = 72;
    let mut canvas = Canvas {
        pixels: vec![0; SIZE * SIZE * 4],
        width: SIZE,
        height: SIZE,
    };
    let color = if active {
        semantic_rgba(theme, SemanticColorRole::ElevatedSurface)
    } else {
        semantic_rgba(theme, SemanticColorRole::SubtleBorder)
    };
    let side = (SIZE / FLYOUT_RASTER_SCALE) as f32;
    canvas.fill_round(
        DockPresentationRect {
            x: 0.0,
            y: 0.0,
            width: side,
            height: side,
        },
        8.0,
        color,
    );
    ShmBufferSnapshot::from_rgba8(SIZE as u32, SIZE as u32, canvas.pixels)
        .map_err(|error| format!("AureaOS clipboard tile snapshot is invalid: {error}"))
}
