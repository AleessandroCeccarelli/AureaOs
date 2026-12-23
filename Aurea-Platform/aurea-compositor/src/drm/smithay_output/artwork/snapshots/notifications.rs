// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Raster snapshots for notification toasts and the system OSD.
//!
//! Geometry comes from `desktop_interaction::notification_toast_layout` and
//! `desktop_interaction::osd::layout`, the same modules pointer input and the
//! presenter use, so drawing and hit testing cannot drift.

use aurea_desktop_api::desktop::DockPresentationRect;
use aurea_desktop_api::desktop_interaction::notification_toast_layout::{
    CLEAR_ALL_HEIGHT, CLEAR_ALL_WIDTH, CardLayout,
};
use aurea_desktop_api::desktop_interaction::osd::layout as osd_layout;
use aurea_desktop_api::desktop_interaction::{OsdKind, OsdSnapshot, ToastEntry, ToastHover};
use aurea_desktop_api::notifications::NotificationUrgency;
use aurea_human_interfaces::localization::NotificationText;

use super::text_canvas::{Canvas, RASTER_SCALE, truncate, wrap};
use super::*;

/// Raster density of toasts and the OSD relative to logical pixels.
pub(crate) const NOTIFICATION_RASTER_SCALE: usize = RASTER_SCALE;

/// Dark, semi-transparent plate of the OSD; the same in Light and Dark themes.
const OSD_PLATE: [u8; 4] = [28, 28, 30, 214];
const OSD_PLATE_BORDER: [u8; 4] = [255, 255, 255, 36];
const OSD_TEXT: [u8; 3] = [245, 245, 245];
const OSD_TRACK: [u8; 4] = [255, 255, 255, 64];
const OSD_FILL: [u8; 4] = [255, 255, 255, 238];

fn canvas_for(size: (f32, f32)) -> Canvas {
    let width = (size.0 as usize) * RASTER_SCALE;
    let height = (size.1 as usize) * RASTER_SCALE;
    Canvas {
        pixels: vec![0; width * height * 4],
        width,
        height,
    }
}

fn relative(rect: DockPresentationRect, origin: DockPresentationRect) -> DockPresentationRect {
    DockPresentationRect {
        x: rect.x - origin.x,
        y: rect.y - origin.y,
        ..rect
    }
}

/// Text of one toast card: application, title, body, action buttons and the
/// hover tints. The material and the Fluent close glyph are separate elements.
pub(crate) fn toast_card_content_snapshot(
    theme: DesktopTheme,
    locale: Locale,
    card: &CardLayout,
    entry: &ToastEntry,
    index: usize,
    hover: Option<ToastHover>,
) -> Result<ShmBufferSnapshot, String> {
    let size = (card.card.width, card.card.height);
    let mut canvas = canvas_for(size);
    let primary = semantic_rgb(theme, SemanticColorRole::PrimaryText);
    let secondary = semantic_rgb(theme, SemanticColorRole::SecondaryText);
    let field = semantic_rgba(theme, SemanticColorRole::ElevatedSurface);
    let border = semantic_rgba(theme, SemanticColorRole::SubtleBorder);
    let accent = semantic_rgba(theme, SemanticColorRole::PrimaryAccent);
    let critical = semantic_rgba(theme, SemanticColorRole::Critical);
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
        .unwrap_or_else(|| NotificationText::UnknownApp.resolve(locale));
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
    ShmBufferSnapshot::from_rgba8(canvas.width as u32, canvas.height as u32, canvas.pixels)
        .map_err(|error| format!("AureaOS toast snapshot is invalid: {error}"))
}

/// The "Clear all" button under the stack.
pub(crate) fn toast_clear_all_snapshot(
    theme: DesktopTheme,
    locale: Locale,
    hovered: bool,
) -> Result<ShmBufferSnapshot, String> {
    let size = (CLEAR_ALL_WIDTH, CLEAR_ALL_HEIGHT);
    let mut canvas = canvas_for(size);
    let resolved = resolve_notification_material(theme, false);
    let fill = if hovered {
        semantic_rgba(theme, SemanticColorRole::ElevatedSurface)
    } else {
        resolved.0
    };
    canvas.fill_round(
        DockPresentationRect {
            x: 0.0,
            y: 0.0,
            width: size.0,
            height: size.1,
        },
        size.1 / 2.0,
        resolved.1,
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
    let label = NotificationText::ClearAll.resolve(locale);
    let approx_width = label.chars().count() as f32 * 13.0 * 0.55;
    canvas.text(
        label,
        (size.0 - approx_width).max(8.0) / 2.0,
        size.1 / 2.0 + 4.5,
        13.0,
        semantic_rgb(theme, SemanticColorRole::PrimaryText),
    )?;
    ShmBufferSnapshot::from_rgba8(canvas.width as u32, canvas.height as u32, canvas.pixels)
        .map_err(|error| format!("AureaOS clear-all snapshot is invalid: {error}"))
}

/// Notification material fill and border; opaque when transparency is reduced.
pub(crate) fn resolve_notification_material(
    theme: DesktopTheme,
    reduced_transparency: bool,
) -> ([u8; 4], [u8; 4]) {
    let material = resolve_material(MaterialRole::Notification, color_scheme(theme))
        .expect("canonical notification material must resolve");
    let fill = if reduced_transparency {
        material.opaque_fallback.or(material.fill)
    } else {
        material.fill
    }
    .expect("canonical notification fill must resolve");
    let mut border = material.border.unwrap_or(fill);
    if reduced_transparency {
        border.alpha = 255;
    }
    (
        [fill.red, fill.green, fill.blue, fill.alpha],
        [border.red, border.green, border.blue, border.alpha],
    )
}

/// The whole OSD plate: dark translucent material, percentage and level bar.
/// The Fluent icon is a separate element above it.
pub(crate) fn osd_plate_snapshot(osd: &OsdSnapshot) -> Result<ShmBufferSnapshot, String> {
    let plate = DockPresentationRect {
        x: 0.0,
        y: 0.0,
        width: osd_layout::PLATE_WIDTH,
        height: osd_layout::PLATE_HEIGHT,
    };
    let mut canvas = canvas_for((plate.width, plate.height));
    let radius = aurea_human_interfaces::resolve_radius(aurea_human_interfaces::RadiusRole::Panel)
        .expect("canonical panel radius token must resolve");
    canvas.fill_round(plate, radius, OSD_PLATE_BORDER);
    canvas.fill_round(
        DockPresentationRect {
            x: 1.0,
            y: 1.0,
            width: plate.width - 2.0,
            height: plate.height - 2.0,
        },
        radius - 1.0,
        OSD_PLATE,
    );

    let shown_level = if osd.event.kind == OsdKind::Volume && osd.event.muted {
        0
    } else {
        osd.event.level_percent
    };
    let label = format!("{shown_level}%");
    let approx_width = label.chars().count() as f32 * 18.0 * 0.58;
    canvas.text(
        &label,
        (plate.width - approx_width) / 2.0,
        osd_layout::ICON_SIZE + osd_layout::PADDING + 26.0,
        18.0,
        OSD_TEXT,
    )?;

    let bar = osd_layout::bar_rect(plate);
    canvas.blend_round(bar, bar.height / 2.0, OSD_TRACK);
    let fill = osd_layout::bar_fill_rect(bar, shown_level);
    if fill.width >= 1.0 {
        canvas.blend_round(
            DockPresentationRect {
                width: fill.width.max(bar.height),
                ..fill
            },
            bar.height / 2.0,
            OSD_FILL,
        );
    }
    ShmBufferSnapshot::from_rgba8(canvas.width as u32, canvas.height as u32, canvas.pixels)
        .map_err(|error| format!("AureaOS OSD snapshot is invalid: {error}"))
}


/// Responsive keyboard-identification dialog content. The Fluent glyphs are
/// separate foreground elements so the symbol is always composed before text.
pub(crate) fn keyboard_identification_snapshot(
    theme: DesktopTheme,
    locale: Locale,
    presentation: &aurea_desktop_api::input::keyboard::KeyboardIdentificationPresentation,
    layout: aurea_desktop_api::input::keyboard::KeyboardIdentificationDialogLayout,
) -> Result<ShmBufferSnapshot, String> {
    let width = (layout.dialog.width * RASTER_SCALE as f32).round() as usize;
    let height = (layout.dialog.height * RASTER_SCALE as f32).round() as usize;
    if width == 0 || height == 0 || width > 2048 || height > 1200 {
        return Err("Keyboard identification dialog dimensions are unsupported".to_owned());
    }
    let mut canvas = Canvas { pixels: vec![0; width * height * 4], width, height };
    let primary = semantic_rgb(theme, SemanticColorRole::PrimaryText);
    let secondary = semantic_rgb(theme, SemanticColorRole::SecondaryText);
    let accent = semantic_rgba(theme, SemanticColorRole::PrimaryButtonFill);
    let accent_text = semantic_rgb(theme, SemanticColorRole::TextOnAccent);
    let elevated = semantic_rgba(theme, SemanticColorRole::ElevatedSurface);
    let border = semantic_rgba(theme, SemanticColorRole::SubtleBorder);
    let language = locale.language_tag().split('-').next().unwrap_or("en");
    let (title, instruction, key_label, manual, cancel) = match language {
        "it" => ("Identifichiamo la tastiera", "Premi il tasto immediatamente a destra dello Shift sinistro.", "Tasto identificativo", "Seleziona manualmente", "Annulla"),
        "de" => ("Tastatur identifizieren", "Drücke die Taste direkt rechts neben der linken Umschalttaste.", "Erkennungstaste", "Manuell auswählen", "Abbrechen"),
        "fr" => ("Identifier le clavier", "Appuyez sur la touche juste à droite de Maj gauche.", "Touche d’identification", "Sélectionner manuellement", "Annuler"),
        "es" => ("Identificar teclado", "Pulsa la tecla justo a la derecha de Mayús izquierda.", "Tecla de identificación", "Seleccionar manualmente", "Cancelar"),
        _ => ("Identify your keyboard", "Press the key immediately to the right of Left Shift.", "Identification key", "Choose manually", "Cancel"),
    };
    let scale = RASTER_SCALE as f32;
    let local = |rect: aurea_desktop_api::input::keyboard::KeyboardIdentificationRect| {
        DockPresentationRect { x: rect.x - layout.dialog.x, y: rect.y - layout.dialog.y, width: rect.width, height: rect.height }
    };
    canvas.fill_round(
        DockPresentationRect { x: 0.0, y: 0.0, width: layout.dialog.width, height: layout.dialog.height },
        18.0,
        [0, 0, 0, 0],
    );
    let title_rect = local(layout.title);
    let instruction_rect = local(layout.instruction);
    let key_rect = local(layout.key_hint);
    let manual_rect = local(layout.manual_action);
    let cancel_rect = local(layout.cancel_action);
    let close_rect = local(layout.close_action);
    canvas.text(title, title_rect.x + 2.0, title_rect.y + title_rect.height * 0.72, if layout.compact { 13.0 } else { 20.0 }, primary)?;
    canvas.text(&truncate(&presentation.device_name, if layout.compact { 28 } else { 48 }), title_rect.x + 2.0, title_rect.y + title_rect.height + 2.0, if layout.compact { 8.0 } else { 10.0 }, secondary)?;
    for (index, line) in wrap(instruction, if layout.compact { 34 } else { 66 }, if layout.compact { 2 } else { 3 }).iter().enumerate() {
        canvas.text(line, instruction_rect.x + 2.0, instruction_rect.y + 12.0 + index as f32 * if layout.compact { 10.0 } else { 15.0 }, if layout.compact { 8.0 } else { 12.0 }, secondary)?;
    }
    canvas.fill_round(key_rect, 8.0, elevated);
    canvas.fill_round(
        DockPresentationRect { x: key_rect.x + 1.0, y: key_rect.y + 1.0, width: key_rect.width - 2.0, height: key_rect.height - 2.0 },
        7.0,
        border,
    );
    canvas.text(key_label, key_rect.x + 10.0, key_rect.y + key_rect.height * 0.68, if layout.compact { 8.0 } else { 11.0 }, primary)?;
    canvas.fill_round(manual_rect, 8.0, accent);
    canvas.text(manual, manual_rect.x + 8.0, manual_rect.y + manual_rect.height * 0.64, if layout.compact { 7.0 } else { 10.0 }, accent_text)?;
    canvas.fill_round(cancel_rect, 8.0, elevated);
    canvas.text(cancel, cancel_rect.x + 8.0, cancel_rect.y + cancel_rect.height * 0.64, if layout.compact { 7.0 } else { 10.0 }, primary)?;
    canvas.fill_round(close_rect, close_rect.height / 2.0, border);
    // Keep an explicit reference to the raster scale in this builder: all
    // geometry above is logical and Canvas::text applies the shared scale.
    let _ = scale;
    ShmBufferSnapshot::from_rgba8(canvas.width as u32, canvas.height as u32, canvas.pixels)
        .map_err(|error| format!("AureaOS keyboard identification snapshot is invalid: {error}"))
}
