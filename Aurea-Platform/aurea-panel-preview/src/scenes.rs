// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Panel Preview
// Copyright (C) 2026 Alessandro Ceccarelli

//! Ready-made scenes: notification toasts, the notification center, the
//! volume/brightness OSD and the Quick Settings panel.

use std::path::Path;

use aurea_desktop_api::appearance::SemanticColorRole;
use aurea_desktop_api::desktop::DockPresentationRect;
use aurea_desktop_api::desktop_interaction::notification_center_layout::{
    close_rect as center_close_rect, panel_rect as center_panel_rect, row_rect as center_row_rect,
    visible_rows,
};
use aurea_desktop_api::desktop_interaction::notification_toast_layout::stack_layout;
use aurea_desktop_api::desktop_interaction::osd::layout as osd_layout;
use aurea_desktop_api::desktop_interaction::quick_sliders_layout::icon_rect as slider_icon_rect;
use aurea_desktop_api::desktop_interaction::quick_tiles_layout::{
    REFERENCE_HEIGHT, REFERENCE_WIDTH, panel_rect as quick_panel_rect, tile_icon_rect,
};
use aurea_desktop_api::desktop_interaction::{
    CenterSnapshot, OsdEvent, OsdKind, OsdSnapshot, QuickSlider, QuickSliderState,
    QuickSlidersSnapshot, QuickTile, QuickTileState, QuickTilesSnapshot, ToastEntry, ToastHover,
};
use aurea_desktop_api::notifications::{NotificationAction, NotificationId, NotificationUrgency};
use aurea_human_interfaces::localization::Locale;
use aurea_human_interfaces::{RadiusRole, SymbolName, resolve_radius};

use crate::compose::{Frame, glyph_snapshot, panel_snapshot};
use crate::snapshots::{
    floating_panel_material, preview_semantic_rgb, resolve_notification_material, snapshot, style,
};
use crate::DesktopTheme;

/// Logical size of the reference Lenovo 330-15AST panel.
pub const OUTPUT: (usize, usize) = (1366, 768);
/// Default raster density (what `output_raster_scale` gives a 1x/1.5x laptop).
pub const DEFAULT_RASTER: usize = 2;

fn entry(
    id: &str,
    app: Option<&str>,
    title: &str,
    body: Option<&str>,
    urgency: NotificationUrgency,
    actions: &[(&str, &str)],
) -> ToastEntry {
    ToastEntry {
        id: NotificationId::new(id).expect("valid preview id"),
        app_name: app.map(str::to_owned),
        title: title.to_owned(),
        body: body.map(str::to_owned),
        urgency,
        actions: actions
            .iter()
            .map(|(id, label)| NotificationAction::new(*id, *label).expect("valid preview action"))
            .collect(),
    }
}

/// Sample notifications: plain, with actions, long text, critical.
pub fn sample_toasts(locale: Locale) -> Vec<ToastEntry> {
    let (messages, calendar, update, battery) = match locale {
        Locale::Italian => (
            (
                "Messaggi",
                "Giulia Rossi",
                "Ci vediamo alle otto davanti al cinema? Porto io i biglietti, tu pensa ai popcorn.",
            ),
            (
                "Calendario",
                "Riunione tra 10 minuti",
                "Revisione dell'architettura di AureaOS, sala Colosseo.",
            ),
            (
                "Aggiornamenti di sistema",
                "Aggiornamento pronto",
                "Sono disponibili 12 aggiornamenti. Riavvia quando vuoi per completare l'installazione di tutti i pacchetti.",
            ),
            (
                "Batteria",
                "Batteria quasi scarica",
                "Resta il 5%. Collega l'alimentatore per non perdere il lavoro.",
            ),
        ),
        _ => (
            (
                "Messages",
                "Julia Ross",
                "See you at eight in front of the cinema? I'll bring the tickets, you take care of the popcorn.",
            ),
            (
                "Calendar",
                "Meeting in 10 minutes",
                "AureaOS architecture review, Colosseum room.",
            ),
            (
                "System updates",
                "Update ready",
                "12 updates are available. Restart whenever you like to finish installing every package.",
            ),
            (
                "Battery",
                "Battery almost empty",
                "5% remaining. Plug in the charger so you do not lose your work.",
            ),
        ),
    };
    let (reply, snooze, restart, later) = match locale {
        Locale::Italian => ("Rispondi", "Posticipa", "Riavvia ora", "Più tardi"),
        _ => ("Reply", "Snooze", "Restart now", "Later"),
    };
    vec![
        entry(
            "1",
            Some(messages.0),
            messages.1,
            Some(messages.2),
            NotificationUrgency::Normal,
            &[("reply", reply), ("mute", snooze)],
        ),
        entry(
            "2",
            Some(calendar.0),
            calendar.1,
            Some(calendar.2),
            NotificationUrgency::Normal,
            &[],
        ),
        entry(
            "3",
            Some(update.0),
            update.1,
            Some(update.2),
            NotificationUrgency::Normal,
            &[("restart", restart), ("later", later)],
        ),
        entry(
            "4",
            Some(battery.0),
            battery.1,
            Some(battery.2),
            NotificationUrgency::Critical,
            &[],
        ),
    ]
}

/// Draws the toast stack the way `prepare_toasts` composes it (settled, no motion).
pub fn toast_scene(
    theme: DesktopTheme,
    locale: Locale,
    hover: Option<ToastHover>,
    raster: usize,
) -> Result<Frame, String> {
    let r = raster as f32;
    let mut frame = Frame::wallpaper(OUTPUT.0, OUTPUT.1, theme);
    let toasts = sample_toasts(locale);
    let counts: Vec<usize> = toasts.iter().map(|entry| entry.actions.len()).collect();
    let layout = stack_layout((OUTPUT.0 as f32, OUTPUT.1 as f32), &counts);
    let (fill, border) = resolve_notification_material(theme, false);
    let radius = resolve_radius(RadiusRole::Notification)
        .ok_or("notification radius token missing")?
        * r;
    let ink = preview_semantic_rgb(theme, SemanticColorRole::PrimaryText);

    for (index, card) in layout.cards.iter().enumerate() {
        let rect = card.card;
        let panel = panel_snapshot(
            (rect.width * r) as u32,
            (rect.height * r) as u32,
            radius,
            fill,
            border,
        );
        frame.blend(&panel, rect, 1.0);
        let content =
            snapshot(aurea_panel_raster::toast_card_content(
            &style(theme, locale, raster),
            card,
            &toasts[index],
            index,
            hover,
        )?)?;
        frame.blend(&content, rect, 1.0);
        let side = card.close.width * 0.6;
        let close = DockPresentationRect {
            x: card.close.x + (card.close.width - side) / 2.0,
            y: card.close.y + (card.close.height - side) / 2.0,
            width: side,
            height: side,
        };
        frame.blend(
            &glyph_snapshot(SymbolName::WindowClose, (side * r) as u32, ink)?,
            close,
            1.0,
        );
    }
    if let Some(clear) = layout.clear_all {
        let hovered = hover == Some(ToastHover::ClearAll);
        frame.blend(
            &snapshot(aurea_panel_raster::toast_clear_all(
                &style(theme, locale, raster),
                hovered,
            )?)?,
            clear,
            1.0,
        );
    }
    Ok(frame)
}

/// Draws one OSD plate with its Fluent glyph, centered a little below the middle.
pub fn osd_scene(
    theme: DesktopTheme,
    kind: OsdKind,
    level: u8,
    muted: bool,
    raster: usize,
) -> Result<Frame, String> {
    let r = raster as f32;
    let mut frame = Frame::wallpaper(OUTPUT.0, OUTPUT.1, theme);
    let osd = OsdSnapshot {
        event: OsdEvent {
            kind,
            level_percent: level,
            muted,
        },
        opacity: 1.0,
    };
    let plate = osd_layout::plate_rect((OUTPUT.0 as f32, OUTPUT.1 as f32))
        .ok_or("OSD does not fit the output")?;
    frame.blend(
        &snapshot(aurea_panel_raster::osd_plate(
            &style(theme, Locale::default(), raster),
            &osd,
        )?)?,
        plate,
        1.0,
    );
    let shown = if kind == OsdKind::Volume && muted {
        0
    } else {
        level
    };
    let symbol = match kind {
        OsdKind::Volume if muted || shown == 0 => SymbolName::AudioVolumeMute,
        OsdKind::Volume => SymbolName::AudioVolume,
        OsdKind::DisplayBrightness => SymbolName::DisplayBrightness,
        OsdKind::KeyboardBrightness => SymbolName::InputKeyboard,
    };
    let icon = osd_layout::icon_rect(plate);
    // The plate is dark in both themes, so its glyph is white.
    frame.blend(
        &glyph_snapshot(symbol, (icon.width * r) as u32, [255, 255, 255])?,
        icon,
        1.0,
    );
    Ok(frame)
}

/// The notification center (Win+N) open on the right edge.
pub fn notification_center_scene(
    theme: DesktopTheme,
    locale: Locale,
    empty: bool,
    raster: usize,
) -> Result<Frame, String> {
    let r = raster as f32;
    let mut frame = Frame::wallpaper(OUTPUT.0, OUTPUT.1, theme);
    let output = (OUTPUT.0 as f32, OUTPUT.1 as f32);
    let panel = center_panel_rect(output).ok_or("notification center does not fit the output")?;
    let (fill, border) = resolve_notification_material(theme, false);
    let radius = resolve_radius(RadiusRole::Notification)
        .ok_or("notification radius token missing")?
        * r;
    frame.blend(
        &panel_snapshot(
            (panel.width * r) as u32,
            (panel.height * r) as u32,
            radius,
            fill,
            border,
        ),
        panel,
        1.0,
    );
    let entries = if empty {
        Vec::new()
    } else {
        sample_toasts(locale)
    };
    let center = CenterSnapshot {
        open: true,
        entries,
    };
    frame.blend(
        &snapshot(aurea_panel_raster::notification_center_content(
            &style(theme, locale, raster),
            panel,
            &center,
        )?)?,
        panel,
        1.0,
    );
    let ink = preview_semantic_rgb(theme, SemanticColorRole::PrimaryText);
    for index in 0..center.entries.len().min(visible_rows(panel)) {
        let close = center_close_rect(center_row_rect(panel, index));
        let side = close.width * 0.6;
        let rect = DockPresentationRect {
            x: close.x + (close.width - side) / 2.0,
            y: close.y + (close.height - side) / 2.0,
            width: side,
            height: side,
        };
        frame.blend(
            &glyph_snapshot(SymbolName::WindowClose, (side * r) as u32, ink)?,
            rect,
            1.0,
        );
    }
    Ok(frame)
}

/// Quick Settings above the Dock: tiles, sliders and their Fluent glyphs.
pub fn quick_settings_scene(
    theme: DesktopTheme,
    locale: Locale,
    raster: usize,
) -> Result<Frame, String> {
    let r = raster as f32;
    let mut frame = Frame::wallpaper(OUTPUT.0, OUTPUT.1, theme);
    let output = (OUTPUT.0 as f32, OUTPUT.1 as f32);
    let panel = quick_panel_rect(output, None);
    let (fill, border) = floating_panel_material(theme, false);
    let radius = resolve_radius(RadiusRole::Panel).ok_or("panel radius token missing")? * r;
    frame.blend(
        &panel_snapshot(
            (panel.width * r) as u32,
            (panel.height * r) as u32,
            radius,
            fill,
            border,
        ),
        panel,
        1.0,
    );

    let tiles = QuickTilesSnapshot {
        do_not_disturb: QuickTileState {
            available: true,
            on: true,
        },
        airplane_mode: QuickTileState {
            available: true,
            on: false,
        },
    };
    let sliders = QuickSlidersSnapshot {
        brightness: Some(QuickSliderState {
            percent: 70,
            muted: false,
        }),
        volume: Some(QuickSliderState {
            percent: 40,
            muted: false,
        }),
    };
    // The panel is drawn in its 256 x 160 reference space at an integer
    // density covering its physical width, then fitted over the panel
    // rectangle, as the presenter does.
    frame.blend(
        &snapshot(aurea_panel_raster::quick_settings_surface(
            &style(theme, locale, raster),
            tiles,
            sliders,
        )?)?,
        panel,
        1.0,
    );

    let place = |icon: DockPresentationRect| DockPresentationRect {
        x: panel.x + panel.width * icon.x / REFERENCE_WIDTH,
        y: panel.y + panel.height * icon.y / REFERENCE_HEIGHT,
        width: panel.width * icon.width / REFERENCE_WIDTH,
        height: panel.height * icon.height / REFERENCE_HEIGHT,
    };
    let ink = preview_semantic_rgb(theme, SemanticColorRole::PrimaryText);
    for tile in QuickTile::ALL {
        let state = tiles.state(tile);
        let symbol = match tile {
            QuickTile::DoNotDisturb => SymbolName::DoNotDisturb,
            QuickTile::AirplaneMode => SymbolName::Airplane,
        };
        let rect = place(tile_icon_rect(tile));
        let (color, opacity) = if state.available && state.on {
            ([255, 255, 255], 1.0)
        } else if state.available {
            (ink, 1.0)
        } else {
            (ink, 0.4)
        };
        frame.blend(
            &glyph_snapshot(symbol, (rect.width * r) as u32, color)?,
            rect,
            opacity,
        );
    }
    for slider in QuickSlider::ALL {
        let (Some(state), Some(icon)) = (sliders.state(slider), slider_icon_rect(&sliders, slider))
        else {
            continue;
        };
        let symbol = match slider {
            QuickSlider::Brightness if state.percent < 50 => SymbolName::DisplayBrightnessLow,
            QuickSlider::Brightness => SymbolName::DisplayBrightness,
            QuickSlider::Volume if state.muted || state.percent == 0 => SymbolName::AudioVolumeMute,
            QuickSlider::Volume if state.percent < 50 => SymbolName::AudioVolumeLow,
            QuickSlider::Volume => SymbolName::AudioVolume,
        };
        let rect = place(icon);
        frame.blend(
            &glyph_snapshot(symbol, (rect.width * r) as u32, ink)?,
            rect,
            1.0,
        );
    }
    Ok(frame)
}

/// Writes every preview scene into `directory`.
pub fn render_all(directory: &Path, raster: usize) -> Result<Vec<String>, String> {
    std::fs::create_dir_all(directory)
        .map_err(|error| format!("{}: {error}", directory.display()))?;
    let mut written = Vec::new();
    let mut save = |name: &str, frame: Frame| -> Result<(), String> {
        frame.save_png(&directory.join(name))?;
        written.push(name.to_owned());
        Ok(())
    };
    for (label, theme) in [("light", DesktopTheme::Light), ("dark", DesktopTheme::Dark)] {
        save(
            &format!("toasts-{label}.png"),
            toast_scene(theme, Locale::Italian, None, raster)?,
        )?;
        save(
            &format!("toasts-{label}-hover.png"),
            toast_scene(theme, Locale::Italian, Some(ToastHover::Close(0)), raster)?,
        )?;
        save(
            &format!("osd-volume-{label}.png"),
            osd_scene(theme, OsdKind::Volume, 65, false, raster)?,
        )?;
        save(
            &format!("osd-muted-{label}.png"),
            osd_scene(theme, OsdKind::Volume, 40, true, raster)?,
        )?;
        save(
            &format!("osd-brightness-{label}.png"),
            osd_scene(theme, OsdKind::DisplayBrightness, 30, false, raster)?,
        )?;
        save(
            &format!("notification-center-{label}.png"),
            notification_center_scene(theme, Locale::Italian, false, raster)?,
        )?;
        save(
            &format!("notification-center-empty-{label}.png"),
            notification_center_scene(theme, Locale::Italian, true, raster)?,
        )?;
        save(
            &format!("quick-settings-{label}.png"),
            quick_settings_scene(theme, Locale::Italian, raster)?,
        )?;
    }
    Ok(written)
}

#[cfg(test)]
#[path = "../tests/unit/scenes_tests.rs"]
mod tests;
