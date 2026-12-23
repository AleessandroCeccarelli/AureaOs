// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Panel Preview
// Copyright (C) 2026 Alessandro Ceccarelli

//! Ready-made scenes: the notification toast stack and the volume/brightness OSD.

use std::path::Path;

use aurea_desktop_api::appearance::SemanticColorRole;
use aurea_desktop_api::desktop::DockPresentationRect;
use aurea_desktop_api::desktop_interaction::notification_toast_layout::stack_layout;
use aurea_desktop_api::desktop_interaction::osd::layout as osd_layout;
use aurea_desktop_api::desktop_interaction::{
    OsdEvent, OsdKind, OsdSnapshot, ToastEntry, ToastHover,
};
use aurea_desktop_api::notifications::{NotificationAction, NotificationId, NotificationUrgency};
use aurea_human_interfaces::localization::Locale;
use aurea_human_interfaces::{RadiusRole, SymbolName, resolve_radius};

use crate::compose::{Frame, glyph_snapshot, panel_snapshot};
use crate::snapshots::{
    DesktopTheme, osd_plate_snapshot, preview_semantic_rgb, resolve_notification_material,
    toast_card_content_snapshot, toast_clear_all_snapshot,
};

/// Logical size of the reference Lenovo 330-15AST panel.
pub const OUTPUT: (usize, usize) = (1366, 768);
/// Raster density the compositor uses for these panels.
const RASTER: f32 = 2.0;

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
) -> Result<Frame, String> {
    let mut frame = Frame::wallpaper(OUTPUT.0, OUTPUT.1, theme);
    let toasts = sample_toasts(locale);
    let counts: Vec<usize> = toasts.iter().map(|entry| entry.actions.len()).collect();
    let layout = stack_layout((OUTPUT.0 as f32, OUTPUT.1 as f32), &counts);
    let (fill, border) = resolve_notification_material(theme, false);
    let radius = resolve_radius(RadiusRole::Notification)
        .ok_or("notification radius token missing")?
        * RASTER;
    let ink = preview_semantic_rgb(theme, SemanticColorRole::PrimaryText);

    for (index, card) in layout.cards.iter().enumerate() {
        let rect = card.card;
        let panel = panel_snapshot(
            (rect.width * RASTER) as u32,
            (rect.height * RASTER) as u32,
            radius,
            fill,
            border,
        );
        frame.blend(&panel, rect, 1.0);
        let content =
            toast_card_content_snapshot(theme, locale, card, &toasts[index], index, hover)?;
        frame.blend(&content, rect, 1.0);
        let side = card.close.width * 0.6;
        let close = DockPresentationRect {
            x: card.close.x + (card.close.width - side) / 2.0,
            y: card.close.y + (card.close.height - side) / 2.0,
            width: side,
            height: side,
        };
        frame.blend(
            &glyph_snapshot(SymbolName::WindowClose, (side * RASTER) as u32, ink)?,
            close,
            1.0,
        );
    }
    if let Some(clear) = layout.clear_all {
        let hovered = hover == Some(ToastHover::ClearAll);
        frame.blend(
            &toast_clear_all_snapshot(theme, locale, hovered)?,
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
) -> Result<Frame, String> {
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
    frame.blend(&osd_plate_snapshot(&osd)?, plate, 1.0);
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
        &glyph_snapshot(symbol, (icon.width * RASTER) as u32, [255, 255, 255])?,
        icon,
        1.0,
    );
    Ok(frame)
}

/// Writes every preview scene into `directory`.
pub fn render_all(directory: &Path) -> Result<Vec<String>, String> {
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
            toast_scene(theme, Locale::Italian, None)?,
        )?;
        save(
            &format!("toasts-{label}-hover.png"),
            toast_scene(theme, Locale::Italian, Some(ToastHover::Close(0)))?,
        )?;
        save(
            &format!("osd-volume-{label}.png"),
            osd_scene(theme, OsdKind::Volume, 65, false)?,
        )?;
        save(
            &format!("osd-muted-{label}.png"),
            osd_scene(theme, OsdKind::Volume, 40, true)?,
        )?;
        save(
            &format!("osd-brightness-{label}.png"),
            osd_scene(theme, OsdKind::DisplayBrightness, 30, false)?,
        )?;
    }
    Ok(written)
}

#[cfg(test)]
#[path = "../tests/unit/scenes_tests.rs"]
mod tests;
