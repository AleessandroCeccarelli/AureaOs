// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! System Settings, context menu and power confirmation snapshots.

use super::*;


pub(super) fn panel_dimmer_snapshot() -> Result<ShmBufferSnapshot, String> {
    const SIZE: usize = 256;
    const ALPHA: u8 = 112;
    let mut pixels = vec![0_u8; SIZE * SIZE * 4];
    let (pixel_chunks, remainder) = pixels.as_chunks_mut::<4>();
    debug_assert!(remainder.is_empty());
    for pixel in pixel_chunks {
        *pixel = [0, 0, 0, ALPHA];
    }
    ShmBufferSnapshot::from_rgba8(SIZE as u32, SIZE as u32, pixels)
        .map_err(|error| format!("AureaOS panel dimmer is invalid: {error}"))
}

pub(super) fn context_menu_labels_key(
    menu: &aurea_desktop_api::desktop::DesktopContextMenuLayout,
    theme: DesktopTheme,
    locale: Locale,
) -> DesktopIconTextureKey {
    use std::hash::{Hash, Hasher};

    let bounds = menu.placement().bounds();
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    locale.language_tag().hash(&mut hasher);
    match theme {
        DesktopTheme::Light => 1_u8,
        DesktopTheme::Dark => 2_u8,
    }
    .hash(&mut hasher);
    bounds.width().hash(&mut hasher);
    bounds.height().hash(&mut hasher);
    for item in menu.items() {
        item.command().hash(&mut hasher);
        item.is_enabled().hash(&mut hasher);
        item.region().hash(&mut hasher);
        let row = item.bounds();
        row.origin().x.hash(&mut hasher);
        row.origin().y.hash(&mut hasher);
        row.width().hash(&mut hasher);
        row.height().hash(&mut hasher);
    }
    DesktopIconTextureKey {
        asset_id: "system:context-menu-localized-labels",
        revision: hasher.finish(),
        pixel_size: bounds.width(),
    }
}

pub(super) fn context_menu_labels_snapshot(
    menu: &aurea_desktop_api::desktop::DesktopContextMenuLayout,
    theme: DesktopTheme,
    locale: Locale,
) -> Result<ShmBufferSnapshot, String> {
    use aurea_desktop_api::desktop::DesktopContextMenuRegion;

    let bounds = menu.placement().bounds();
    let width =
        usize::try_from(bounds.width()).map_err(|_| "Context menu width is not representable")?;
    let height =
        usize::try_from(bounds.height()).map_err(|_| "Context menu height is not representable")?;
    if width == 0 || height == 0 || width > 2048 || height > 4096 {
        return Err(
            "Context menu label surface dimensions are outside the supported range".to_owned(),
        );
    }

    let foreground = semantic_rgb(theme, SemanticColorRole::PrimaryText);
    let mut pixels = vec![0_u8; width * height * 4];
    let origin = bounds.origin();
    for item in menu.items() {
        // The primary command strip is intentionally icon-led, like a compact
        // command bar. Secondary rows always pair the semantic glyph with text.
        if matches!(item.region(), DesktopContextMenuRegion::Primary) {
            continue;
        }
        let presentation = aurea_human_interfaces::MenuCommandPresentation::new(item.command());
        let label = presentation.label(locale);
        let row = item.bounds();
        let row_origin = row.origin();
        let x = 48;
        let baseline = usize::try_from(row_origin.y.saturating_sub(origin.y))
            .unwrap_or(0)
            .saturating_add(24)
            .min(height.saturating_sub(1)) as i32;
        draw_ui_text(
            &mut pixels,
            width,
            height,
            label,
            x,
            baseline,
            14.0,
            if item.is_enabled() {
                foreground
            } else {
                semantic_rgb(theme, SemanticColorRole::SecondaryText)
            },
        )?;
    }
    ShmBufferSnapshot::from_rgba8(width as u32, height as u32, pixels)
        .map_err(|error| format!("AureaOS localized context-menu labels are invalid: {error}"))
}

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
fn settings_section_presentation(
    section: aurea_desktop_api::desktop_interaction::SettingsSection,
    locale: Locale,
) -> (usize, &'static str) {
    use aurea_desktop_api::desktop_interaction::SettingsSection as Section;
    let (index, label) = match section {
        Section::General => (0, SettingsText::General),
        Section::Appearance => (1, SettingsText::Appearance),
        Section::DisplayVideo => (2, SettingsText::DisplayVideo),
        Section::Network => (3, SettingsText::Network),
        Section::BluetoothDevices => (4, SettingsText::BluetoothDevices),
        Section::Sound => (5, SettingsText::Sound),
        Section::Power => (6, SettingsText::Power),
        Section::Keyboard => (7, SettingsText::Keyboard),
        Section::Pointing => (8, SettingsText::Pointing),
        Section::WindowManagement => (9, SettingsText::WindowManagement),
        Section::PrivacySecurity => (10, SettingsText::PrivacySecurity),
        Section::Accessibility => (11, SettingsText::Accessibility),
        Section::About => (12, SettingsText::About),
    };
    (index, label.resolve(locale))
}

fn bluetooth_service_label(uuid: &str) -> &'static str {
    let short = uuid.rsplit('-').next().unwrap_or(uuid);
    match short.to_ascii_lowercase().as_str() {
        "110a" => "Audio source",
        "110b" => "Audio output",
        "111e" => "Hands-free",
        "111f" => "Hands-free gateway",
        "1105" => "File transfer",
        "1124" => "Input / HID",
        "180a" => "Device information",
        "180f" => "Battery",
        _ => "Other service",
    }
}

/// Dedicated high-resolution canvas for the unified System Settings surface.
/// Draws an AureaOS semantic toggle using the active Settings palette.
fn draw_bluetooth_toggle(
    pixels: &mut [u8],
    x: usize,
    y: usize,
    enabled: bool,
    accent: [u8; 4],
    border: [u8; 4],
    thumb: [u8; 4],
) {
    let track = if enabled { accent } else { border };
    fill_rounded_panel_rect(pixels, x, y, x + 44, y + 20, 10, track);
    let thumb_x = if enabled { x + 26 } else { x + 4 };
    fill_rounded_panel_rect(pixels, thumb_x, y + 3, thumb_x + 14, y + 17, 7, thumb);
}

fn system_settings_snapshot(
    theme: DesktopTheme,
    section: aurea_desktop_api::desktop_interaction::SettingsSection,
    bluetooth: &aurea_desktop_api::desktop_interaction::BluetoothSettingsPresentation,
    secret_input: Option<&aurea_desktop_api::credential_interaction::SecretInputSnapshot>,
    locale: Locale,
) -> Result<ShmBufferSnapshot, String> {
    const WIDTH: usize = 960;
    const HEIGHT: usize = 600;
    const SIDEBAR: usize = 276;
    let background = material_rgba(theme, MaterialRole::WindowMica);
    let primary = semantic_rgb(theme, SemanticColorRole::PrimaryText);
    let secondary = semantic_rgb(theme, SemanticColorRole::SecondaryText);
    let border = semantic_rgba(theme, SemanticColorRole::SubtleBorder);
    let sidebar = semantic_rgba(theme, SemanticColorRole::PanelSurface);
    let elevated = semantic_rgba(theme, SemanticColorRole::ElevatedSurface);
    let accent = semantic_rgba(theme, SemanticColorRole::PrimaryAccent);
    let mut pixels = vec![0_u8; WIDTH * HEIGHT * 4];
    for pixel in pixels.chunks_exact_mut(4) {
        pixel.copy_from_slice(&background);
    }

    fill_rounded_panel_rect(&mut pixels, 12, 12, WIDTH - 12, HEIGHT - 12, 20, border);
    fill_rounded_panel_rect(&mut pixels, 14, 14, WIDTH - 14, HEIGHT - 14, 18, background);
    fill_rounded_panel_rect(&mut pixels, 18, 18, SIDEBAR, HEIGHT - 18, 14, sidebar);
    fill_panel_rect(&mut pixels, SIDEBAR, 18, SIDEBAR + 2, HEIGHT - 18, border);
    draw_ui_text(&mut pixels, WIDTH, HEIGHT, "AureaOS", 42, 58, 18.0, primary)?;

    let categories = [
        SettingsText::General,
        SettingsText::Appearance,
        SettingsText::DisplayVideo,
        SettingsText::Network,
        SettingsText::BluetoothDevices,
        SettingsText::Sound,
        SettingsText::Power,
        SettingsText::Keyboard,
        SettingsText::Pointing,
        SettingsText::WindowManagement,
        SettingsText::PrivacySecurity,
        SettingsText::Accessibility,
        SettingsText::About,
    ];
    let (selected, title) = settings_section_presentation(section, locale);
    for (index, label) in categories.iter().enumerate() {
        let baseline = 112 + index * 36;
        if index == selected {
            fill_rounded_panel_rect(
                &mut pixels,
                30,
                baseline - 22,
                SIDEBAR - 20,
                baseline + 8,
                8,
                [accent[0], accent[1], accent[2], 72],
            );
            fill_rounded_panel_rect(&mut pixels, 30, baseline - 18, 34, baseline + 4, 3, accent);
        }
        draw_ui_text(
            &mut pixels,
            WIDTH,
            HEIGHT,
            label.resolve(locale),
            52,
            baseline,
            10.0,
            if index == selected {
                primary
            } else {
                secondary
            },
        )?;
    }

    draw_ui_text(&mut pixels, WIDTH, HEIGHT, title, 324, 76, 25.0, primary)?;

    if section == aurea_desktop_api::desktop_interaction::SettingsSection::BluetoothDevices {
        use aurea_desktop_api::desktop_interaction::BluetoothPairingPresentationKind as Pairing;
        if let Some(adapter) = bluetooth.adapters.first() {
            draw_ui_text(
                &mut pixels,
                WIDTH,
                HEIGHT,
                &adapter.name,
                326,
                112,
                12.0,
                primary,
            )?;
            let paired_total = bluetooth
                .devices
                .iter()
                .filter(|device| device.paired)
                .count();
            let connected_total = bluetooth
                .devices
                .iter()
                .filter(|device| device.connected)
                .count();
            let device_summary = format!("{paired_total} paired  ·  {connected_total} connected");
            draw_ui_text(
                &mut pixels,
                WIDTH,
                HEIGHT,
                &device_summary,
                440,
                112,
                8.0,
                secondary,
            )?;
            draw_ui_text(
                &mut pixels,
                WIDTH,
                HEIGHT,
                if adapter.powered { "On" } else { "Off" },
                340,
                140,
                9.0,
                secondary,
            )?;
            // Native AureaOS switches: semantic accent track when enabled,
            // neutral track when disabled, and a high-contrast thumb.
            draw_bluetooth_toggle(
                &mut pixels,
                864,
                131,
                adapter.powered,
                accent,
                border,
                elevated,
            );
            draw_ui_text(
                &mut pixels,
                WIDTH,
                HEIGHT,
                "Visibility",
                326,
                170,
                10.0,
                primary,
            )?;
            draw_ui_text(
                &mut pixels,
                WIDTH,
                HEIGHT,
                if adapter.discoverable {
                    "Visible to nearby devices"
                } else {
                    "Hidden"
                },
                440,
                170,
                9.0,
                secondary,
            )?;
            draw_bluetooth_toggle(
                &mut pixels,
                864,
                161,
                adapter.discoverable,
                accent,
                border,
                elevated,
            );
            draw_ui_text(
                &mut pixels,
                WIDTH,
                HEIGHT,
                "Find devices",
                326,
                204,
                10.0,
                primary,
            )?;
            draw_ui_text(
                &mut pixels,
                WIDTH,
                HEIGHT,
                if adapter.discovering {
                    "Stop searching"
                } else {
                    "Search for devices"
                },
                812,
                204,
                9.0,
                accent,
            )?;
        } else {
            draw_ui_text(
                &mut pixels,
                WIDTH,
                HEIGHT,
                "Bluetooth adapter unavailable",
                326,
                140,
                10.0,
                secondary,
            )?;
        }

        draw_ui_text(
            &mut pixels,
            WIDTH,
            HEIGHT,
            "Known and paired devices",
            326,
            232,
            11.0,
            primary,
        )?;
        draw_ui_text(
            &mut pixels,
            WIDTH,
            HEIGHT,
            "Select a profile to change access",
            700,
            232,
            7.0,
            secondary,
        )?;
        let mut y = 256usize;
        let paired_devices = bluetooth
            .devices
            .iter()
            .filter(|device| device.paired)
            .take(2);
        let nearby_devices = bluetooth
            .devices
            .iter()
            .filter(|device| !device.paired)
            .take(2);
        let mut paired_count = 0usize;
        for device in paired_devices {
            paired_count += 1;
            let state = if device.connected {
                "Connected"
            } else {
                "Paired"
            };
            let battery = device
                .battery_percentage
                .map(|percentage| {
                    let label = if locale.language_tag().starts_with("it") {
                        "Batteria"
                    } else {
                        "Battery"
                    };
                    format!("  ·  {label} {percentage}%")
                })
                .unwrap_or_default();
            let line = format!("{}  ·  {}{}", device.name, state, battery);
            fill_rounded_panel_rect(
                &mut pixels,
                326,
                y.saturating_sub(13),
                914,
                y + 24,
                6,
                border,
            );
            fill_rounded_panel_rect(
                &mut pixels,
                328,
                y.saturating_sub(11),
                912,
                y + 22,
                5,
                elevated,
            );
            draw_ui_text(
                &mut pixels,
                WIDTH,
                HEIGHT,
                &line,
                340,
                y as i32,
                9.0,
                primary,
            )?;
            for (index, uuid) in device.service_uuids.iter().take(3).enumerate() {
                let access = device
                    .service_access
                    .iter()
                    .find(|(service_uuid, _)| service_uuid.eq_ignore_ascii_case(uuid))
                    .map(|(_, access)| match access {
                        aurea_desktop_api::desktop_interaction::BluetoothServiceAccess::Ask => {
                            "Ask"
                        }
                        aurea_desktop_api::desktop_interaction::BluetoothServiceAccess::Allow => {
                            "Allow"
                        }
                        aurea_desktop_api::desktop_interaction::BluetoothServiceAccess::Block => {
                            "Block"
                        }
                    })
                    .unwrap_or("Ask");
                let profile = format!("{} · {}", bluetooth_service_label(uuid), access);
                let profile_x = 340 + index as i32 * 128;
                draw_ui_text(
                    &mut pixels,
                    WIDTH,
                    HEIGHT,
                    &profile,
                    profile_x,
                    (y + 12) as i32,
                    7.0,
                    secondary,
                )?;
            }
            draw_ui_text(
                &mut pixels,
                WIDTH,
                HEIGHT,
                if device.connected {
                    "Disconnect"
                } else {
                    "Connect"
                },
                760,
                y as i32,
                8.0,
                accent,
            )?;
            draw_ui_text(
                &mut pixels,
                WIDTH,
                HEIGHT,
                if device.trusted { "Untrust" } else { "Trust" },
                830,
                y as i32,
                7.0,
                secondary,
            )?;
            draw_ui_text(
                &mut pixels,
                WIDTH,
                HEIGHT,
                "Forget",
                878,
                y as i32,
                7.0,
                secondary,
            )?;
            y += 34;
        }
        if paired_count == 0 {
            draw_ui_text(
                &mut pixels,
                WIDTH,
                HEIGHT,
                "No known paired devices",
                340,
                y as i32,
                8.0,
                secondary,
            )?;
            y += 24;
        }
        let nearby_total = bluetooth
            .devices
            .iter()
            .filter(|device| !device.paired)
            .count();
        let nearby_heading = format!("Nearby devices  ·  {nearby_total} found");
        draw_ui_text(
            &mut pixels,
            WIDTH,
            HEIGHT,
            &nearby_heading,
            326,
            y as i32,
            10.0,
            primary,
        )?;
        y += 22;
        let mut nearby_count = 0usize;
        for device in nearby_devices {
            nearby_count += 1;
            let line = format!("{}  ·  Available", device.name);
            fill_rounded_panel_rect(
                &mut pixels,
                326,
                y.saturating_sub(13),
                914,
                y + 8,
                6,
                border,
            );
            fill_rounded_panel_rect(
                &mut pixels,
                328,
                y.saturating_sub(11),
                912,
                y + 6,
                5,
                elevated,
            );
            draw_ui_text(
                &mut pixels,
                WIDTH,
                HEIGHT,
                &line,
                340,
                y as i32,
                9.0,
                primary,
            )?;
            draw_ui_text(
                &mut pixels,
                WIDTH,
                HEIGHT,
                "Pair",
                760,
                y as i32,
                8.0,
                accent,
            )?;
            y += 34;
        }
        if nearby_count == 0 {
            draw_ui_text(
                &mut pixels,
                WIDTH,
                HEIGHT,
                "Search for devices to pair a new accessory",
                340,
                y as i32,
                8.0,
                secondary,
            )?;
        }
        if let Some((_, device_id, prompt)) = bluetooth.pending_pairings.first() {
            let prompt_title = match prompt {
                Pairing::RequestPinCode => "Enter the device PIN",
                Pairing::RequestPasskey => "Enter the passkey",
                Pairing::ConfirmPasskey { .. } => "Confirm that the codes match",
                Pairing::AuthorizePairing => "Allow this device to pair?",
                Pairing::AuthorizeService { .. } => "Authorize this Bluetooth service?",
                Pairing::DisplayPasskey { .. } => "Enter this passkey on the device",
                Pairing::DisplayPinCode { .. } => "Enter this PIN on the device",
            };
            fill_rounded_panel_rect(&mut pixels, 326, 448, 914, 522, 10, border);
            fill_rounded_panel_rect(&mut pixels, 328, 450, 912, 520, 9, elevated);
            if secret_input.is_none() {
                draw_ui_text(
                    &mut pixels,
                    WIDTH,
                    HEIGHT,
                    prompt_title,
                    344,
                    476,
                    10.0,
                    primary,
                )?;
            }
            let detail = match prompt {
                Pairing::AuthorizeService { uuid } => format!("Requested access: {uuid}"),
                _ => device_id
                    .rsplit('/')
                    .next()
                    .unwrap_or("Bluetooth device")
                    .to_owned(),
            };
            draw_ui_text(
                &mut pixels,
                WIDTH,
                HEIGHT,
                &detail,
                344,
                500,
                8.0,
                secondary,
            )?;
            if let Pairing::ConfirmPasskey { passkey } | Pairing::DisplayPasskey { passkey, .. } =
                prompt
            {
                draw_ui_text(
                    &mut pixels,
                    WIDTH,
                    HEIGHT,
                    &format!("{passkey:06}"),
                    760,
                    500,
                    12.0,
                    primary,
                )?;
            }
            if matches!(
                prompt,
                Pairing::ConfirmPasskey { .. }
                    | Pairing::AuthorizePairing
                    | Pairing::AuthorizeService { .. }
            ) {
                draw_ui_text(&mut pixels, WIDTH, HEIGHT, "Accept", 720, 512, 8.0, accent)?;
                draw_ui_text(
                    &mut pixels,
                    WIDTH,
                    HEIGHT,
                    "Reject",
                    820,
                    512,
                    8.0,
                    secondary,
                )?;
            }
            if let Some(input) = secret_input {
                let italian = locale.language_tag().starts_with("it");
                let title = match (input.request.purpose, italian) {
                    (
                        aurea_desktop_api::credential_interaction::SecretPurpose::BluetoothPin,
                        true,
                    ) => "Inserisci il PIN Bluetooth",
                    (
                        aurea_desktop_api::credential_interaction::SecretPurpose::BluetoothPin,
                        false,
                    ) => "Enter Bluetooth PIN",
                    (
                        aurea_desktop_api::credential_interaction::SecretPurpose::BluetoothPasskey,
                        true,
                    ) => "Inserisci il codice a sei cifre",
                    (
                        aurea_desktop_api::credential_interaction::SecretPurpose::BluetoothPasskey,
                        false,
                    ) => "Enter six-digit passkey",
                    (_, true) => "Inserisci la credenziale",
                    (_, false) => "Enter system credential",
                };
                draw_ui_text(&mut pixels, WIDTH, HEIGHT, title, 344, 476, 10.0, primary)?;
                fill_rounded_panel_rect(&mut pixels, 560, 484, 704, 510, 6, border);
                fill_rounded_panel_rect(&mut pixels, 562, 486, 702, 508, 5, elevated);
                let masked = if input.entered_bytes == 0 {
                    if italian { "Digita qui" } else { "Type here" }.to_owned()
                } else {
                    "•".repeat(input.entered_bytes.min(16))
                };
                draw_ui_text(&mut pixels, WIDTH, HEIGHT, &masked, 572, 502, 9.0, primary)?;
                draw_ui_text(
                    &mut pixels,
                    WIDTH,
                    HEIGHT,
                    if italian { "Conferma" } else { "Submit" },
                    720,
                    512,
                    8.0,
                    accent,
                )?;
                draw_ui_text(
                    &mut pixels,
                    WIDTH,
                    HEIGHT,
                    if italian { "Annulla" } else { "Cancel" },
                    820,
                    512,
                    8.0,
                    secondary,
                )?;
            }
        }
    }
    if section != aurea_desktop_api::desktop_interaction::SettingsSection::BluetoothDevices {
        fill_rounded_panel_rect(&mut pixels, 324, 104, 916, 146, 10, border);
        fill_rounded_panel_rect(&mut pixels, 326, 106, 914, 144, 9, elevated);
        fill_rounded_panel_rect(&mut pixels, 354, 126, 660, 129, 2, border);

        fill_rounded_panel_rect(&mut pixels, 324, 170, 916, 310, 12, border);
        fill_rounded_panel_rect(&mut pixels, 326, 172, 914, 308, 11, elevated);
        fill_rounded_panel_rect(&mut pixels, 354, 204, 430, 210, 2, accent);
        fill_rounded_panel_rect(&mut pixels, 354, 232, 850, 236, 2, border);
        fill_rounded_panel_rect(&mut pixels, 354, 254, 790, 258, 2, border);
        fill_rounded_panel_rect(&mut pixels, 354, 276, 720, 280, 2, border);
        for (left, right) in [(324, 510), (526, 712), (728, 916)] {
            fill_rounded_panel_rect(&mut pixels, left, 342, right, 474, 10, border);
            fill_rounded_panel_rect(&mut pixels, left + 2, 340, right - 2, 470, 9, elevated);
            fill_rounded_panel_rect(&mut pixels, left + 22, 370, right - 24, 374, 2, border);
            fill_rounded_panel_rect(&mut pixels, left + 22, 394, right - 42, 398, 2, border);
            fill_rounded_panel_rect(&mut pixels, left + 22, 418, right - 60, 422, 2, border);
        }
        draw_ui_text(
            &mut pixels,
            WIDTH,
            HEIGHT,
            "AureaOS",
            324,
            536,
            10.0,
            secondary,
        )?;
    }
    ShmBufferSnapshot::from_rgba8(WIDTH as u32, HEIGHT as u32, pixels)
        .map_err(|error| format!("AureaOS System Settings artwork is invalid: {error}"))
}
