// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Panel Raster
// Copyright (C) 2026 Alessandro Ceccarelli

//! Content raster of the notification center: header, rows and empty state.
//! The panel material and the Fluent close glyphs are separate elements.

use aurea_desktop_api::appearance::{ColorScheme, SemanticColorRole};
use aurea_desktop_api::desktop::DockPresentationRect;
use aurea_desktop_api::desktop_interaction::notification_center_layout::{
    HEADER_HEIGHT, clamp_first_visible, clear_all_rect, row_rect, scroll_thumb, visible_rows,
};
use aurea_desktop_api::desktop_interaction::{CenterSnapshot, ToastEntry};
use aurea_desktop_api::notifications::NotificationUrgency;
use aurea_human_interfaces::RadiusRole;
use aurea_human_interfaces::localization::{Locale, NotificationCenterText, NotificationText};

use crate::{
    Canvas, PanelStyle, RasterSurface,
    palette::{radius, semantic_rgb, semantic_rgba},
    text::{truncate, wrap},
};

fn relative(rect: DockPresentationRect, origin: DockPresentationRect) -> DockPresentationRect {
    DockPresentationRect {
        x: rect.x - origin.x,
        y: rect.y - origin.y,
        ..rect
    }
}

fn draw_row(
    canvas: &mut Canvas,
    scheme: ColorScheme,
    locale: Locale,
    row: DockPresentationRect,
    entry: &ToastEntry,
) -> Result<(), String> {
    let primary = semantic_rgb(scheme, SemanticColorRole::PrimaryText);
    let secondary = semantic_rgb(scheme, SemanticColorRole::SecondaryText);
    let tile = semantic_rgba(scheme, SemanticColorRole::ElevatedSurface);
    let critical = semantic_rgba(scheme, SemanticColorRole::Critical);
    canvas.fill_round(row, radius(RadiusRole::Notification), tile);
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

pub fn notification_center_content(
    style: &PanelStyle,
    panel: DockPresentationRect,
    center: &CenterSnapshot,
) -> Result<RasterSurface, String> {
    let scheme = style.scheme;
    let locale = style.locale;
    let mut canvas = style.canvas(panel.width.floor(), panel.height.floor())?;
    let primary = semantic_rgb(scheme, SemanticColorRole::PrimaryText);
    let secondary = semantic_rgb(scheme, SemanticColorRole::SecondaryText);
    let button = semantic_rgba(scheme, SemanticColorRole::ElevatedSurface);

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
        canvas.text_centered(
            label,
            (clear.x, clear.width),
            clear.y + clear.height / 2.0 + 4.0,
            12.0,
            primary,
        )?;
    }
    let visible = visible_rows(panel);
    let first = clamp_first_visible(center.first_visible, center.entries.len(), visible);
    for (index, entry) in center.entries.iter().skip(first).take(visible).enumerate() {
        draw_row(
            &mut canvas,
            scheme,
            locale,
            relative(row_rect(panel, index), panel),
            entry,
        )?;
    }
    if let Some(thumb) = scroll_thumb(panel, center.entries.len(), center.first_visible) {
        let [r, g, b] = secondary;
        canvas.blend_round(relative(thumb, panel), thumb.width / 2.0, [r, g, b, 110]);
    }
    canvas.finish()
}
