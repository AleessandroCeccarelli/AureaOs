// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Content raster of the notification center: header, rows and empty state.
//! The panel material and the Fluent close glyphs are separate elements.

use aurea_desktop_api::desktop::DockPresentationRect;
use aurea_desktop_api::desktop_interaction::notification_center_layout::{
    HEADER_HEIGHT, clear_all_rect, row_rect, visible_rows,
};
use aurea_desktop_api::desktop_interaction::{CenterSnapshot, ToastEntry};
use aurea_desktop_api::notifications::NotificationUrgency;
use aurea_human_interfaces::localization::{NotificationCenterText, NotificationText};

use super::text_canvas::{Canvas, RASTER_SCALE, truncate, wrap};
use super::*;

fn relative(rect: DockPresentationRect, origin: DockPresentationRect) -> DockPresentationRect {
    DockPresentationRect {
        x: rect.x - origin.x,
        y: rect.y - origin.y,
        ..rect
    }
}

fn draw_row(
    canvas: &mut Canvas,
    theme: DesktopTheme,
    locale: Locale,
    row: DockPresentationRect,
    entry: &ToastEntry,
) -> Result<(), String> {
    let primary = semantic_rgb(theme, SemanticColorRole::PrimaryText);
    let secondary = semantic_rgb(theme, SemanticColorRole::SecondaryText);
    let tile = semantic_rgba(theme, SemanticColorRole::ElevatedSurface);
    let critical = semantic_rgba(theme, SemanticColorRole::Critical);
    canvas.fill_round(row, 8.0, tile);
    if entry.urgency == NotificationUrgency::Critical {
        canvas.fill_round(
            DockPresentationRect {
                x: row.x,
                y: row.y + 14.0,
                width: 3.0,
                height: row.height - 28.0,
            },
            1.5,
            critical,
        );
    }
    let app = entry
        .app_name
        .as_deref()
        .unwrap_or_else(|| NotificationText::UnknownApp.resolve(locale));
    canvas.text(
        &truncate(app, 34),
        row.x + 16.0,
        row.y + 24.0,
        11.0,
        secondary,
    )?;
    canvas.text(
        &truncate(&entry.title, 36),
        row.x + 16.0,
        row.y + 44.0,
        14.0,
        primary,
    )?;
    if let Some(body) = &entry.body {
        for (line, text) in wrap(body, 48, 2).iter().enumerate() {
            canvas.text(
                text,
                row.x + 16.0,
                row.y + 62.0 + line as f32 * 15.0,
                12.0,
                secondary,
            )?;
        }
    }
    Ok(())
}

pub(crate) fn notification_center_content_snapshot(
    theme: DesktopTheme,
    locale: Locale,
    panel: DockPresentationRect,
    center: &CenterSnapshot,
) -> Result<ShmBufferSnapshot, String> {
    let (width, height) = (
        panel.width as usize * RASTER_SCALE,
        panel.height as usize * RASTER_SCALE,
    );
    let mut canvas = Canvas {
        pixels: vec![0; width * height * 4],
        width,
        height,
    };
    let primary = semantic_rgb(theme, SemanticColorRole::PrimaryText);
    let secondary = semantic_rgb(theme, SemanticColorRole::SecondaryText);
    let button = semantic_rgba(theme, SemanticColorRole::ElevatedSurface);

    canvas.text(
        NotificationCenterText::Title.resolve(locale),
        20.0,
        HEADER_HEIGHT / 2.0 + 6.0,
        18.0,
        primary,
    )?;
    if center.entries.is_empty() {
        canvas.text(
            NotificationCenterText::Empty.resolve(locale),
            20.0,
            HEADER_HEIGHT + 40.0,
            13.0,
            secondary,
        )?;
    } else {
        let clear = relative(clear_all_rect(panel), panel);
        canvas.fill_round(clear, clear.height / 2.0, button);
        let label = NotificationCenterText::ClearAll.resolve(locale);
        let approx = label.chars().count() as f32 * 12.0 * 0.55;
        canvas.text(
            label,
            clear.x + (clear.width - approx).max(8.0) / 2.0,
            clear.y + clear.height / 2.0 + 4.0,
            12.0,
            primary,
        )?;
    }
    for (index, entry) in center.entries.iter().take(visible_rows(panel)).enumerate() {
        draw_row(
            &mut canvas,
            theme,
            locale,
            relative(row_rect(panel, index), panel),
            entry,
        )?;
    }
    ShmBufferSnapshot::from_rgba8(canvas.width as u32, canvas.height as u32, canvas.pixels)
        .map_err(|error| format!("AureaOS notification center snapshot is invalid: {error}"))
}
