// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Raster snapshot of the keyboard-identification dialog.

use aurea_desktop_api::desktop::DockPresentationRect;
use aurea_panel_raster::{truncate, wrap};

use super::shell_raster::{panel_style, upload};
use super::*;

/// Raster density of this dialog relative to logical pixels.
const RASTER_SCALE: usize = 2;

/// Responsive keyboard-identification dialog content. The Fluent glyphs are
/// separate foreground elements so the symbol is always composed before text.
pub(crate) fn keyboard_identification_snapshot(
    theme: DesktopTheme,
    locale: Locale,
    presentation: &aurea_desktop_api::input::keyboard::KeyboardIdentificationPresentation,
    layout: aurea_desktop_api::input::keyboard::KeyboardIdentificationDialogLayout,
) -> Result<ShmBufferSnapshot, String> {
    if layout.dialog.width < 1.0
        || layout.dialog.height < 1.0
        || layout.dialog.width > 1024.0
        || layout.dialog.height > 600.0
    {
        return Err("Keyboard identification dialog dimensions are unsupported".to_owned());
    }
    let mut canvas = panel_style(theme, locale, RASTER_SCALE)
        .canvas(layout.dialog.width, layout.dialog.height)?;
    let primary = semantic_rgb(theme, SemanticColorRole::PrimaryText);
    let secondary = semantic_rgb(theme, SemanticColorRole::SecondaryText);
    let accent = semantic_rgba(theme, SemanticColorRole::PrimaryButtonFill);
    let accent_text = semantic_rgb(theme, SemanticColorRole::TextOnAccent);
    let elevated = semantic_rgba(theme, SemanticColorRole::ElevatedSurface);
    let border = semantic_rgba(theme, SemanticColorRole::SubtleBorder);
    let language = locale.language_tag().split('-').next().unwrap_or("en");
    let (title, instruction, key_label, manual, cancel) = match language {
        "it" => (
            "Identifichiamo la tastiera",
            "Premi il tasto immediatamente a destra dello Shift sinistro.",
            "Tasto identificativo",
            "Seleziona manualmente",
            "Annulla",
        ),
        "de" => (
            "Tastatur identifizieren",
            "Drücke die Taste direkt rechts neben der linken Umschalttaste.",
            "Erkennungstaste",
            "Manuell auswählen",
            "Abbrechen",
        ),
        "fr" => (
            "Identifier le clavier",
            "Appuyez sur la touche juste à droite de Maj gauche.",
            "Touche d’identification",
            "Sélectionner manuellement",
            "Annuler",
        ),
        "es" => (
            "Identificar teclado",
            "Pulsa la tecla justo a la derecha de Mayús izquierda.",
            "Tecla de identificación",
            "Seleccionar manualmente",
            "Cancelar",
        ),
        _ => (
            "Identify your keyboard",
            "Press the key immediately to the right of Left Shift.",
            "Identification key",
            "Choose manually",
            "Cancel",
        ),
    };
    let local = |rect: aurea_desktop_api::input::keyboard::KeyboardIdentificationRect| {
        DockPresentationRect {
            x: rect.x - layout.dialog.x,
            y: rect.y - layout.dialog.y,
            width: rect.width,
            height: rect.height,
        }
    };
    canvas.fill_round(
        DockPresentationRect {
            x: 0.0,
            y: 0.0,
            width: layout.dialog.width,
            height: layout.dialog.height,
        },
        18.0,
        [0, 0, 0, 0],
    );
    let title_rect = local(layout.title);
    let instruction_rect = local(layout.instruction);
    let key_rect = local(layout.key_hint);
    let manual_rect = local(layout.manual_action);
    let cancel_rect = local(layout.cancel_action);
    let close_rect = local(layout.close_action);
    canvas.text(
        title,
        title_rect.x + 2.0,
        title_rect.y + title_rect.height * 0.72,
        if layout.compact { 13.0 } else { 20.0 },
        primary,
    )?;
    canvas.text(
        &truncate(
            &presentation.device_name,
            if layout.compact { 28 } else { 48 },
        ),
        title_rect.x + 2.0,
        title_rect.y + title_rect.height + 2.0,
        if layout.compact { 8.0 } else { 10.0 },
        secondary,
    )?;
    for (index, line) in wrap(
        instruction,
        if layout.compact { 34 } else { 66 },
        if layout.compact { 2 } else { 3 },
    )
    .iter()
    .enumerate()
    {
        canvas.text(
            line,
            instruction_rect.x + 2.0,
            instruction_rect.y + 12.0 + index as f32 * if layout.compact { 10.0 } else { 15.0 },
            if layout.compact { 8.0 } else { 12.0 },
            secondary,
        )?;
    }
    canvas.fill_round(key_rect, 8.0, elevated);
    canvas.fill_round(
        DockPresentationRect {
            x: key_rect.x + 1.0,
            y: key_rect.y + 1.0,
            width: key_rect.width - 2.0,
            height: key_rect.height - 2.0,
        },
        7.0,
        border,
    );
    canvas.text(
        key_label,
        key_rect.x + 10.0,
        key_rect.y + key_rect.height * 0.68,
        if layout.compact { 8.0 } else { 11.0 },
        primary,
    )?;
    canvas.fill_round(manual_rect, 8.0, accent);
    canvas.text(
        manual,
        manual_rect.x + 8.0,
        manual_rect.y + manual_rect.height * 0.64,
        if layout.compact { 7.0 } else { 10.0 },
        accent_text,
    )?;
    canvas.fill_round(cancel_rect, 8.0, elevated);
    canvas.text(
        cancel,
        cancel_rect.x + 8.0,
        cancel_rect.y + cancel_rect.height * 0.64,
        if layout.compact { 7.0 } else { 10.0 },
        primary,
    )?;
    canvas.fill_round(close_rect, close_rect.height / 2.0, border);
    upload(canvas.finish()?)
}
