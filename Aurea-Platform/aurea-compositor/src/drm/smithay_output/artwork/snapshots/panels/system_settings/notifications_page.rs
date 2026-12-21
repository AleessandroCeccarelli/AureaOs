// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! The "Notifications" page of System Settings: Do Not Disturb, the push
//! server and the applications registered for push.
//!
//! Rectangles come from
//! `aurea_desktop_api::desktop_interaction::notification_settings_layout`, the
//! same ones pointer input uses.

use aurea_desktop_api::desktop::DockPresentationRect;
use aurea_desktop_api::desktop_interaction::NotificationSettingsSnapshot;
use aurea_desktop_api::desktop_interaction::notification_settings_layout as layout;
use aurea_human_interfaces::localization::NotificationSettingsText as Text;

use super::*;

const WIDTH: usize = 960;
const HEIGHT: usize = 600;
const DESCRIPTION_CHARS: usize = 80;

fn clip(text: &str, max: usize) -> String {
    let mut out: String = text.chars().take(max).collect();
    if text.chars().count() > max {
        out.push('…');
    }
    out
}

struct Palette {
    primary: [u8; 3],
    secondary: [u8; 3],
    border: [u8; 4],
    elevated: [u8; 4],
    accent: [u8; 4],
}

fn card(pixels: &mut [u8], rect: DockPresentationRect, palette: &Palette) {
    let (l, t) = (rect.x as usize, rect.y as usize);
    let (r, b) = (
        (rect.x + rect.width) as usize,
        (rect.y + rect.height) as usize,
    );
    fill_rounded_panel_rect(pixels, l, t, r, b, 10, palette.border);
    fill_rounded_panel_rect(pixels, l + 2, t + 2, r - 2, b - 2, 9, palette.elevated);
}

fn switch(pixels: &mut [u8], rect: DockPresentationRect, on: bool, palette: &Palette) {
    let (x, y) = (rect.x as usize, rect.y as usize);
    let track = if on { palette.accent } else { palette.border };
    fill_rounded_panel_rect(pixels, x, y, x + 44, y + 20, 10, track);
    let thumb_x = if on { x + 26 } else { x + 4 };
    fill_rounded_panel_rect(
        pixels,
        thumb_x,
        y + 3,
        thumb_x + 14,
        y + 17,
        7,
        [255, 255, 255, 255],
    );
}

fn text(
    pixels: &mut [u8],
    value: &str,
    x: f32,
    y: f32,
    size: f32,
    color: [u8; 3],
) -> Result<(), String> {
    draw_ui_text(
        pixels, WIDTH, HEIGHT, value, x as i32, y as i32, size, color,
    )
}

pub(crate) fn draw_notifications_page(
    pixels: &mut [u8],
    theme: DesktopTheme,
    locale: Locale,
    page: &NotificationSettingsSnapshot,
) -> Result<(), String> {
    let palette = Palette {
        primary: semantic_rgb(theme, SemanticColorRole::PrimaryText),
        secondary: semantic_rgb(theme, SemanticColorRole::SecondaryText),
        border: semantic_rgba(theme, SemanticColorRole::SubtleBorder),
        elevated: semantic_rgba(theme, SemanticColorRole::ElevatedSurface),
        accent: semantic_rgba(theme, SemanticColorRole::PrimaryAccent),
    };

    // Do Not Disturb.
    let dnd = layout::dnd_row();
    card(pixels, dnd, &palette);
    text(
        pixels,
        Text::DoNotDisturbTitle.resolve(locale),
        dnd.x + 30.0,
        dnd.y + 28.0,
        15.0,
        palette.primary,
    )?;
    text(
        pixels,
        &clip(
            Text::DoNotDisturbDescription.resolve(locale),
            DESCRIPTION_CHARS,
        ),
        dnd.x + 30.0,
        dnd.y + 50.0,
        11.0,
        palette.secondary,
    )?;
    switch(pixels, layout::dnd_switch(), page.do_not_disturb, &palette);

    // Push server.
    let server = layout::server_row();
    card(pixels, server, &palette);
    text(
        pixels,
        Text::PushServerTitle.resolve(locale),
        server.x + 30.0,
        server.y + 28.0,
        15.0,
        palette.primary,
    )?;
    let detail = if page.push_available {
        clip(&page.push_server, DESCRIPTION_CHARS)
    } else {
        Text::PushUnavailable.resolve(locale).to_owned()
    };
    text(
        pixels,
        &detail,
        server.x + 30.0,
        server.y + 50.0,
        11.0,
        palette.secondary,
    )?;

    // Registered applications.
    let heading = layout::apps_heading();
    text(
        pixels,
        Text::PushAppsHeading.resolve(locale),
        heading.x + 4.0,
        heading.y + 16.0,
        12.0,
        palette.secondary,
    )?;
    if page.push_available && page.push_apps.is_empty() {
        text(
            pixels,
            Text::PushAppsEmpty.resolve(locale),
            heading.x + 4.0,
            layout::app_row(0).y + 24.0,
            12.0,
            palette.secondary,
        )?;
    }
    if !page.push_available {
        return Ok(());
    }
    for (index, entry) in page.push_apps.iter().enumerate() {
        let row = layout::app_row(index);
        card(pixels, row, &palette);
        text(
            pixels,
            &clip(&entry.description, 48),
            row.x + 20.0,
            row.y + 27.0,
            13.0,
            palette.primary,
        )?;
        let button = layout::app_remove_button(index);
        let (l, t) = (button.x as usize, button.y as usize);
        let (r, b) = (
            (button.x + button.width) as usize,
            (button.y + button.height) as usize,
        );
        fill_rounded_panel_rect(pixels, l, t, r, b, 7, palette.border);
        let label = Text::Remove.resolve(locale);
        let approx = label.chars().count() as f32 * 12.0 * 0.55;
        text(
            pixels,
            label,
            button.x + (button.width - approx) / 2.0,
            button.y + 19.0,
            12.0,
            palette.primary,
        )?;
    }
    Ok(())
}
