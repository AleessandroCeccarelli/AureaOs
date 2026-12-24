// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Dedicated artwork for application capability consent.

use super::*;
use super::super::draw_panel_text as draw_ui_text;

fn capability_label(
    capability: aurea_desktop_api::application::ApplicationCapability,
    language: &str,
) -> &'static str {
    use aurea_desktop_api::application::ApplicationCapability as Capability;
    match (language, capability) {
        ("it", Capability::Camera) => "Accedere alla fotocamera",
        ("it", Capability::MicrophoneCapture) => "Usare il microfono",
        ("it", Capability::AudioCapture) => "Acquisire l'audio",
        ("it", Capability::ScreenCapture) => "Acquisire lo schermo",
        ("it", Capability::Notifications) => "Inviare notifiche",
        ("it", Capability::FileRead) => "Leggere file",
        ("it", Capability::FileWrite) => "Modificare file",
        ("it", Capability::ClipboardRead) => "Leggere gli appunti",
        ("it", Capability::ClipboardWrite) => "Modificare gli appunti",
        ("it", Capability::ClipboardHistoryRead) => "Leggere la cronologia appunti",
        ("it", Capability::ClipboardHistoryClear) => "Cancellare la cronologia appunti",
        (_, Capability::Camera) => "Access camera",
        (_, Capability::MicrophoneCapture) => "Use microphone",
        (_, Capability::AudioCapture) => "Capture audio",
        (_, Capability::ScreenCapture) => "Capture screen",
        (_, Capability::Notifications) => "Send notifications",
        (_, Capability::FileRead) => "Read files",
        (_, Capability::FileWrite) => "Write files",
        (_, Capability::ClipboardRead) => "Read clipboard",
        (_, Capability::ClipboardWrite) => "Write clipboard",
        (_, Capability::ClipboardHistoryRead) => "Read clipboard history",
        (_, Capability::ClipboardHistoryClear) => "Clear clipboard history",
        (_, Capability::AppearanceRead) => "Read appearance settings",
        (_, Capability::AppearanceControl) => "Change appearance",
        (_, Capability::WindowManagement) => "Manage windows",
        (_, Capability::WorkspaceRead) => "Read workspaces",
        (_, Capability::NetworkClient) => "Access the network",
        (_, Capability::AudioPlayback) => "Play audio",
        (_, Capability::CredentialBroker) => "Use credential services",
        (_, Capability::DeviceInformation) => "Read device information",
        (_, Capability::SecurityScan) => "Request a security scan",
        (_, Capability::AiInference) => "Use local AI inference",
        (_, Capability::AiRemoteProcessing) => "Send data to a remote AI provider",
        (_, Capability::AiActionProvider) => "Provide AI actions",
    }
}

fn scope_label(
    scope: aurea_desktop_api::application::PermissionScope,
    language: &str,
) -> &'static str {
    match (language, scope) {
        ("it", aurea_desktop_api::application::PermissionScope::Session) => {
            "solo per questa sessione"
        }
        ("it", aurea_desktop_api::application::PermissionScope::Persistent) => "in modo permanente",
        (_, aurea_desktop_api::application::PermissionScope::Session) => "for this session",
        (_, aurea_desktop_api::application::PermissionScope::Persistent) => "persistently",
    }
}

fn shorten(value: &str, max_chars: usize) -> String {
    let mut chars = value.chars();
    let prefix: String = chars.by_ref().take(max_chars).collect();
    if chars.next().is_some() {
        format!("{prefix}…")
    } else {
        prefix
    }
}

pub(crate) fn permission_consent_snapshot(
    theme: DesktopTheme,
    locale: Locale,
    request: Option<&aurea_desktop_api::desktop_interaction::PermissionConsentPresentation>,
    raster_scale: usize,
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

    let mut pixels = vec![0_u8; panel_buffer_len(WIDTH, HEIGHT, raster_scale)];
    pixels
        .as_chunks_mut::<4>()
        .0
        .iter_mut()
        .for_each(|pixel| pixel.copy_from_slice(&background));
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
        draw_ui_text(
            &mut pixels,
            WIDTH,
            HEIGHT,
            heading,
            24,
            35,
            10.0,
            primary_text,
        )?;
        draw_ui_text(
            &mut pixels,
            WIDTH,
            HEIGHT,
            &shorten(&request.application_id, 34),
            24,
            52,
            8.0,
            primary_text,
        )?;
        draw_ui_text(
            &mut pixels,
            WIDTH,
            HEIGHT,
            &format!(
                "{} · {}",
                capability_label(request.capability, language),
                scope_label(request.scope, language)
            ),
            24,
            68,
            7.0,
            secondary_text,
        )?;
        draw_ui_text(
            &mut pixels,
            WIDTH,
            HEIGHT,
            &shorten(&request.purpose, 42),
            24,
            87,
            7.0,
            secondary_text,
        )?;
        fill_rounded_panel_rect(&mut pixels, 24, 118, 124, 140, 7, accent);
        fill_rounded_panel_rect(&mut pixels, 132, 118, 232, 140, 7, elevated_surface);
        draw_ui_text(&mut pixels, WIDTH, HEIGHT, allow, 52, 132, 8.0, accent_text)?;
        draw_ui_text(
            &mut pixels,
            WIDTH,
            HEIGHT,
            deny,
            168,
            132,
            8.0,
            primary_text,
        )?;
    } else {
        draw_ui_text(
            &mut pixels,
            WIDTH,
            HEIGHT,
            "Permission request unavailable",
            24,
            54,
            8.0,
            secondary_text,
        )?;
    }

    ShmBufferSnapshot::from_rgba8(
        (WIDTH * raster_scale) as u32,
        (HEIGHT * raster_scale) as u32,
        pixels,
    )
        .map_err(|error| format!("AureaOS permission-consent artwork is invalid: {error}"))
}
