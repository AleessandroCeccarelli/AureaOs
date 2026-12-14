// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Localized Launcher power-action labels and their cache identity.

use super::*;

pub(super) fn launcher_power_label_key(
    action: PowerAction,
    theme: DesktopTheme,
    locale: Locale,
) -> DesktopIconTextureKey {
    let action_name = match action {
        PowerAction::Shutdown => "shutdown",
        PowerAction::Restart => "restart",
        PowerAction::Suspend => "suspend",
    };
    let theme_name = match theme {
        DesktopTheme::Light => "light",
        DesktopTheme::Dark => "dark",
    };
    let revision = locale.language_tag().bytes().fold(0_u64, |hash, byte| {
        hash.wrapping_mul(31).wrapping_add(u64::from(byte))
    });
    let asset_id = match (action_name, theme_name) {
        ("shutdown", "light") => "system:launcher-power-label:shutdown:light",
        ("shutdown", "dark") => "system:launcher-power-label:shutdown:dark",
        ("restart", "light") => "system:launcher-power-label:restart:light",
        ("restart", "dark") => "system:launcher-power-label:restart:dark",
        ("suspend", "light") => "system:launcher-power-label:suspend:light",
        ("suspend", "dark") => "system:launcher-power-label:suspend:dark",
        _ => unreachable!("power action and theme mapping is exhaustive"),
    };
    DesktopIconTextureKey {
        asset_id,
        revision,
        pixel_size: 96,
    }
}

pub(super) fn launcher_power_label_snapshot(
    action: PowerAction,
    theme: DesktopTheme,
    locale: Locale,
) -> Result<ShmBufferSnapshot, String> {
    const SIZE: usize = 96;
    let label = match action {
        PowerAction::Shutdown => SettingsText::PowerShutdown.resolve(locale),
        PowerAction::Restart => SettingsText::PowerRestart.resolve(locale),
        PowerAction::Suspend => SettingsText::PowerSuspend.resolve(locale),
    };
    let foreground = semantic_rgb(theme, SemanticColorRole::PrimaryText);
    let mut pixels = vec![0_u8; SIZE * SIZE * 4];
    let estimated_width = (label.chars().count() as i32 * 7).min(SIZE as i32);
    let origin_x = ((SIZE as i32 - estimated_width) / 2).max(0);
    draw_ui_text(
        &mut pixels,
        SIZE,
        SIZE,
        label,
        origin_x,
        82,
        11.0,
        foreground,
    )?;
    ShmBufferSnapshot::from_rgba8(SIZE as u32, SIZE as u32, pixels)
        .map_err(|error| format!("AureaOS Launcher power label is invalid: {error}"))
}

/// Builds a neutral panel plate. Real application thumbnails are supplied
/// separately from committed Wayland SHM snapshots.
#[expect(
    clippy::too_many_arguments,
    reason = "The snapshot compositor receives independent, immutable presentation inputs; keeping them explicit avoids coupling the artwork renderer to mutable compositor state."
)]
