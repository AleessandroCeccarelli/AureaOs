// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Launcher panel raster snapshot.

use super::*;

pub(super) fn launcher_content_snapshot(
    theme: DesktopTheme,
    locale: Locale,
) -> Result<ShmBufferSnapshot, String> {
    const WIDTH: usize = 256;
    const HEIGHT: usize = 192;
    let mut pixels = vec![0_u8; WIDTH * HEIGHT * 4];
    let field = semantic_rgba(theme, SemanticColorRole::ElevatedSurface);
    let border = semantic_rgba(theme, SemanticColorRole::SubtleBorder);
    let foreground = semantic_rgb(theme, SemanticColorRole::PrimaryText);
    let secondary = semantic_rgb(theme, SemanticColorRole::SecondaryText);

    // A restrained search surface spans the content width and remains legible
    // over the Colosseum photograph in both approved desktop themes.
    fill_panel_rect(&mut pixels, 18, 18, 238, 50, border);
    fill_panel_rect(&mut pixels, 19, 19, 237, 49, field);
    draw_ui_text(
        &mut pixels,
        WIDTH,
        HEIGHT,
        SettingsText::LauncherSearchPlaceholder.resolve(locale),
        29,
        39,
        8.0,
        secondary,
    )?;

    draw_ui_text(
        &mut pixels,
        WIDTH,
        HEIGHT,
        SettingsText::Favorites.resolve(locale),
        20,
        76,
        10.0,
        foreground,
    )?;
    fill_panel_rect(&mut pixels, 20, 84, 236, 85, border);
    draw_ui_text(
        &mut pixels,
        WIDTH,
        HEIGHT,
        SettingsText::AllApplications.resolve(locale),
        20,
        108,
        10.0,
        foreground,
    )?;
    fill_panel_rect(&mut pixels, 20, 116, 236, 117, border);

    ShmBufferSnapshot::from_rgba8(WIDTH as u32, HEIGHT as u32, pixels)
        .map_err(|error| format!("AureaOS Launcher content snapshot is invalid: {error}"))
}
