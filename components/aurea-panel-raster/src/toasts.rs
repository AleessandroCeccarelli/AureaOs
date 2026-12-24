// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Panel Raster
// Copyright (C) 2026 Alessandro Ceccarelli

//! Notification toast content: application, title, body, actions, hover tints
//! and the "Clear all" button. The card material and the Fluent close glyph
//! are separate elements the presenter composes around this raster.
//!
//! Geometry comes from `desktop_interaction::notification_toast_layout`, the
//! same module pointer input uses, so drawing and hit testing cannot drift.

use aurea_desktop_api::appearance::SemanticColorRole;
use aurea_desktop_api::desktop::DockPresentationRect;
use aurea_desktop_api::desktop_interaction::notification_toast_layout::{
    CLEAR_ALL_HEIGHT, CLEAR_ALL_WIDTH, CardLayout,
};
use aurea_desktop_api::desktop_interaction::{ToastEntry, ToastHover};
use aurea_desktop_api::notifications::NotificationUrgency;
use aurea_human_interfaces::localization::NotificationText;

use crate::{
    PanelStyle, RasterSurface,
    palette::{resolve_notification_material, semantic_rgb, semantic_rgba},
    text::{truncate, wrap},
};

fn relative(rect: DockPresentationRect, origin: DockPresentationRect) -> DockPresentationRect {
    DockPresentationRect {
        x: rect.x - origin.x,
        y: rect.y - origin.y,
        ..rect
    }
}

pub fn toast_card_content(
    style: &PanelStyle,
    card: &CardLayout,
    entry: &ToastEntry,
    index: usize,
    hover: Option<ToastHover>,
) -> Result<RasterSurface, String> {
    let scheme = style.scheme;
    let mut canvas = style.canvas(card.card.width, card.card.height)?;
    let size = (card.card.width, card.card.height);
    let primary = semantic_rgb(scheme, SemanticColorRole::PrimaryText);
    let secondary = semantic_rgb(scheme, SemanticColorRole::SecondaryText);
    let field = semantic_rgba(scheme, SemanticColorRole::ElevatedSurface);
    let border = semantic_rgba(scheme, SemanticColorRole::SubtleBorder);
    let accent = semantic_rgba(scheme, SemanticColorRole::PrimaryAccent);
    let critical = semantic_rgba(scheme, SemanticColorRole::Critical);
    let lit = [accent[0], accent[1], accent[2], 64];

    if entry.urgency == NotificationUrgency::Critical {
        canvas.fill_round(
            DockPresentationRect {
                x: 0.0,
                y: 14.0,
                width: 3.0,
                height: size.1 - 28.0,
            },
            1.5,
            critical,
        );
    }

    let app_name = entry
        .app_name
        .as_deref()
        .unwrap_or_else(|| NotificationText::UnknownApp.resolve(style.locale));
    canvas.text(&truncate(app_name, 34), 16.0, 22.0, 11.0, secondary)?;
    canvas.text(&truncate(&entry.title, 38), 16.0, 41.0, 14.0, primary)?;
    if let Some(body) = &entry.body {
        for (line, text) in wrap(body, 50, 2).iter().enumerate() {
            canvas.text(text, 16.0, 58.0 + line as f32 * 15.0, 12.0, secondary)?;
        }
    }

    if hover == Some(ToastHover::Close(index)) {
        canvas.fill_round(relative(card.close, card.card), 12.0, border);
    }
    for (slot, rect) in card.actions.iter().enumerate() {
        let Some(action) = entry.actions.get(slot) else {
            break;
        };
        let rect = relative(*rect, card.card);
        canvas.fill_round(
            rect,
            6.0,
            if hover == Some(ToastHover::Action(index, slot)) {
                lit
            } else {
                field
            },
        );
        let label = truncate(action.label(), 18);
        let approx_width = label.chars().count() as f32 * 13.0 * 0.55;
        canvas.text(
            &label,
            rect.x + (rect.width - approx_width).max(8.0) / 2.0,
            rect.y + rect.height / 2.0 + 4.5,
            13.0,
            primary,
        )?;
    }
    canvas.finish()
}

/// The "Clear all" button under the stack.
pub fn toast_clear_all(style: &PanelStyle, hovered: bool) -> Result<RasterSurface, String> {
    let scheme = style.scheme;
    let size = (CLEAR_ALL_WIDTH, CLEAR_ALL_HEIGHT);
    let mut canvas = style.canvas(size.0, size.1)?;
    let (material_fill, material_border) = resolve_notification_material(scheme, false);
    let fill = if hovered {
        semantic_rgba(scheme, SemanticColorRole::ElevatedSurface)
    } else {
        material_fill
    };
    canvas.fill_round(
        DockPresentationRect {
            x: 0.0,
            y: 0.0,
            width: size.0,
            height: size.1,
        },
        size.1 / 2.0,
        material_border,
    );
    canvas.fill_round(
        DockPresentationRect {
            x: 1.0,
            y: 1.0,
            width: size.0 - 2.0,
            height: size.1 - 2.0,
        },
        size.1 / 2.0 - 1.0,
        fill,
    );
    let label = NotificationText::ClearAll.resolve(style.locale);
    let approx_width = label.chars().count() as f32 * 13.0 * 0.55;
    canvas.text(
        label,
        (size.0 - approx_width).max(8.0) / 2.0,
        size.1 / 2.0 + 4.5,
        13.0,
        semantic_rgb(scheme, SemanticColorRole::PrimaryText),
    )?;
    canvas.finish()
}
