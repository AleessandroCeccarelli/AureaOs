// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Dedicated artwork for application capability consent.

use super::*;

pub(super) fn permission_consent_snapshot(
    theme: DesktopTheme,
    locale: Locale,
    request: Option<&aurea_desktop_api::desktop_interaction::PermissionConsentPresentation>,
) -> Result<ShmBufferSnapshot, String> {
    const WIDTH: usize = 256;
    const HEIGHT: usize = 160;

    let background = material_rgba(theme, MaterialRole::WindowMica);
    let primary_text = semantic_rgb(theme, SemanticColorRole::PrimaryText);
    let secondary_text = semantic_rgb(theme, SemanticColorRole::SecondaryText);
    let subtle_border = semantic_rgba(theme, SemanticColorRole::SubtleBorder);
    let elevated_surface = semantic_rgba(theme, SemanticColorRole::ElevatedSurface);
    let accent = semantic_rgba(theme, SemanticColorRole::PrimaryButtonFill);
    let accent_text = semantic_rgb(theme, SemanticColorRole::TextOnAccent);

    let mut pixels = vec![0_u8; WIDTH * HEIGHT * 4];
    pixels.chunks_exact_mut(4).for_each(|pixel| pixel.copy_from_slice(&background));
    fill_rounded_panel_rect(&mut pixels, 12, 12, 244, 148, 14, subtle_border);
    fill_rounded_panel_rect(&mut pixels, 18, 18, 238, 142, 12, background);

    let language = locale.language_tag();
    let language = language.split('-').next().unwrap_or("en");
    let (heading, allow, deny) = match language {
        "it" => ("Richiesta di autorizzazione", "Consenti", "Nega"),
        "de" => ("Berechtigungsanfrage", "Erlauben", "Ablehnen"),
        "fr" => ("Demande d’autorisation", "Autoriser", "Refuser"),
        "es" => ("Solicitud de permiso", "Permitir", "Denegar"),
        _ => ("Permission request", "Allow", "Deny"),
    };

    if let Some(request) = request {
        draw_ui_text(&mut pixels, WIDTH, HEIGHT, heading, 24, 35, 10.0, primary_text)?;
        draw_ui_text(&mut pixels, WIDTH, HEIGHT, &request.application_id, 24, 52, 8.0, primary_text)?;
        draw_ui_text(
            &mut pixels, WIDTH, HEIGHT,
            &format!("{:?} · {:?}", request.capability, request.scope),
            24, 68, 7.0, secondary_text,
        )?;
        draw_ui_text(&mut pixels, WIDTH, HEIGHT, &request.purpose, 24, 87, 7.0, secondary_text)?;
        fill_rounded_panel_rect(&mut pixels, 24, 118, 124, 140, 7, accent);
        fill_rounded_panel_rect(&mut pixels, 132, 118, 232, 140, 7, elevated_surface);
        draw_ui_text(&mut pixels, WIDTH, HEIGHT, allow, 52, 132, 8.0, accent_text)?;
        draw_ui_text(&mut pixels, WIDTH, HEIGHT, deny, 168, 132, 8.0, primary_text)?;
    } else {
        draw_ui_text(
            &mut pixels, WIDTH, HEIGHT,
            "Permission request unavailable", 24, 54, 8.0, secondary_text,
        )?;
    }

    ShmBufferSnapshot::from_rgba8(WIDTH as u32, HEIGHT as u32, pixels)
        .map_err(|error| format!("AureaOS permission-consent artwork is invalid: {error}"))
}
