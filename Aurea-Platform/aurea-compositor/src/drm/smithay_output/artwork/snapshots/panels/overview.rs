// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Overview and App Exposé panel snapshots.

use super::*;

pub(crate) struct OverviewPanelSnapshotInput<'a> {
    pub panel: DesktopPanelKind,
    pub power_confirmation:
        Option<aurea_desktop_api::desktop_interaction::PowerConfirmationPresentation>,
    pub permission_consent:
        Option<&'a aurea_desktop_api::desktop_interaction::PermissionConsentPresentation>,
    pub theme: DesktopTheme,
    pub window_management: aurea_desktop_api::window_management::WindowManagementPreferences,
    pub active_workspace: usize,
    pub settings_section: aurea_desktop_api::desktop_interaction::SettingsSection,
    pub bluetooth: &'a aurea_desktop_api::desktop_interaction::BluetoothSettingsPresentation,
    pub secret_input: Option<&'a aurea_desktop_api::credential_interaction::SecretInputSnapshot>,
    pub locale: Locale,
    pub emoji_query: &'a str,
    pub emoji_category: &'a str,
    pub emoji_recents: &'a [String],
    pub clipboard_history: &'a aurea_desktop_api::desktop_interaction::ClipboardHistoryPresentation,
    pub emoji_selected_index: usize,
    pub emoji_selected_variant_index: usize,
    pub input_availability: aurea_desktop_api::desktop_interaction::InputMethodAvailability,
    pub snap_layout_selected_index: usize,
}

pub(crate) fn overview_panel_snapshot(
    input: OverviewPanelSnapshotInput<'_>,
) -> Result<ShmBufferSnapshot, String> {
    let OverviewPanelSnapshotInput {
        panel,
        power_confirmation,
        permission_consent,
        theme,
        window_management,
        active_workspace,
        settings_section,
        bluetooth,
        secret_input,
        locale,
        emoji_query,
        emoji_category,
        emoji_recents,
        clipboard_history,
        emoji_selected_index,
        emoji_selected_variant_index,
        input_availability,
        snap_layout_selected_index,
    } = input;
    if panel == DesktopPanelKind::SystemSettings {
        return system_settings_snapshot(theme, settings_section, bluetooth, secret_input, clipboard_history, locale);
    }
    if panel == DesktopPanelKind::ApplicationPermissionConsent {
        return permission_consent_snapshot(theme, locale, permission_consent);
    }
    const WIDTH: usize = 256;
    const HEIGHT: usize = 160;
    let material = match panel {
        DesktopPanelKind::SnapLayouts => MaterialRole::SnapBar,
        DesktopPanelKind::SystemSettings | DesktopPanelKind::PowerConfirmation => {
            MaterialRole::WindowMica
        }
        DesktopPanelKind::ApplicationPermissionConsent => MaterialRole::WindowMica,
        DesktopPanelKind::Overview
        | DesktopPanelKind::AppExpose
        | DesktopPanelKind::EmojiPicker
        | DesktopPanelKind::ClipboardHistory
        | DesktopPanelKind::ClipboardHistoryClearConfirmation
        | DesktopPanelKind::ContextMenu => MaterialRole::FloatingAcrylic,
    };
    let background = material_rgba(theme, material);
    let primary_text = semantic_rgb(theme, SemanticColorRole::PrimaryText);
    let secondary_text = semantic_rgb(theme, SemanticColorRole::SecondaryText);
    let subtle_border = semantic_rgba(theme, SemanticColorRole::SubtleBorder);
    let panel_surface = semantic_rgba(theme, SemanticColorRole::PanelSurface);
    let elevated_surface = semantic_rgba(theme, SemanticColorRole::ElevatedSurface);
    let accent = semantic_rgba(theme, SemanticColorRole::PrimaryButtonFill);
    let accent_text = semantic_rgb(theme, SemanticColorRole::TextOnAccent);
    let mut pixels = vec![0_u8; WIDTH * HEIGHT * 4];
    if panel == DesktopPanelKind::SnapLayouts {
        // Keep the pixels outside the floating card transparent so the
        // desktop remains visible around its rounded Mica surface.
        fill_rounded_panel_rect(&mut pixels, 8, 8, 248, 152, 18, subtle_border);
        fill_rounded_panel_rect(&mut pixels, 11, 11, 245, 149, 15, background);
    } else {
        let (pixel_chunks, remainder) = pixels.as_chunks_mut::<4>();
        debug_assert!(remainder.is_empty());
        for pixel in pixel_chunks {
            *pixel = background;
        }
        fill_panel_rect(&mut pixels, 12, 12, 244, 148, subtle_border);
        fill_panel_rect(&mut pixels, 18, 18, 238, 142, background);
    }
    if panel == DesktopPanelKind::PowerConfirmation {
        // Distinct visual regions align with the compositor-owned hit targets.
        fill_panel_rect(&mut pixels, 38, 42, 218, 44, accent);
        fill_panel_rect(&mut pixels, 48, 62, 208, 66, subtle_border);
        fill_panel_rect(&mut pixels, 48, 74, 190, 76, elevated_surface);
        fill_panel_rect(&mut pixels, 48, 90, 208, 112, panel_surface);
        fill_panel_rect(&mut pixels, 48, 118, 144, 136, accent);
        fill_panel_rect(&mut pixels, 152, 118, 208, 136, elevated_surface);
    }
    if panel == DesktopPanelKind::SystemSettings {
        // Native Settings scaffold: persistent navigation rail and one
        // focused page. The active category comes from the shared semantic
        // Settings destination, not a renderer-local selection.
        fill_panel_rect(&mut pixels, 19, 19, 82, 141, panel_surface);
        fill_panel_rect(&mut pixels, 82, 19, 84, 141, subtle_border);
        let (selected_row, title) = settings_section_presentation(settings_section, locale);
        let selected_top = 25 + selected_row * 9;
        fill_rounded_panel_rect(
            &mut pixels,
            22,
            selected_top,
            79,
            selected_top + 8,
            3,
            [accent[0], accent[1], accent[2], 72],
        );
        draw_ui_text(&mut pixels, WIDTH, HEIGHT, title, 94, 34, 9.0, primary_text)?;
        fill_panel_rect(&mut pixels, 94, 40, 224, 42, subtle_border);
        for top in [56, 76, 96, 116] {
            fill_rounded_panel_rect(&mut pixels, 94, top, 224, top + 2, 1, subtle_border);
        }
        fill_panel_rect(&mut pixels, 174, 52, 226, 108, elevated_surface);
    }
    match panel {
        DesktopPanelKind::Overview => {
            draw_ui_text(
                &mut pixels,
                WIDTH,
                HEIGHT,
                SettingsText::Overview.resolve(locale),
                24,
                38,
                13.0,
                primary_text,
            )?;
        }
        DesktopPanelKind::SnapLayouts => {
            let tile = semantic_rgba(theme, SemanticColorRole::SoftAccent);
            let text = primary_text;
            let frame = subtle_border;
            draw_ui_text(
                &mut pixels,
                WIDTH,
                HEIGHT,
                SettingsText::ChooseLayout.resolve(locale),
                24,
                38,
                13.0,
                text,
            )?;
            // A quiet header rule anchors the picker title and separates it
            // from the interactive layout cards below.
            fill_rounded_panel_rect(
                &mut pixels,
                24,
                42,
                232,
                44,
                2,
                [subtle_border[0], subtle_border[1], subtle_border[2], 112],
            );
            fill_rounded_panel_rect(&mut pixels, 24, 42, 52, 44, 2, accent);

            // Six compact Windows-style arrangements in a balanced 3×2 grid.
            // Every miniature shares the same card bounds used by pointer hit testing.
            let cards = crate::tiling::snap_layout::SNAP_LAYOUT_CARDS.map(|card| card.bounds);
            let layouts: [[(i32, i32, i32, i32); 4]; 6] = [
                [
                    (29, 54, 57, 78),
                    (61, 54, 89, 78),
                    (0, 0, 0, 0),
                    (0, 0, 0, 0),
                ],
                [
                    (109, 54, 149, 78),
                    (153, 54, 171, 78),
                    (0, 0, 0, 0),
                    (0, 0, 0, 0),
                ],
                [
                    (189, 54, 207, 78),
                    (211, 54, 229, 78),
                    (233, 54, 251, 78),
                    (0, 0, 0, 0),
                ],
                [
                    (29, 104, 69, 128),
                    (73, 104, 89, 115),
                    (73, 117, 89, 128),
                    (0, 0, 0, 0),
                ],
                [
                    (109, 104, 137, 115),
                    (141, 104, 169, 115),
                    (109, 117, 137, 128),
                    (141, 117, 169, 128),
                ],
                [
                    (189, 104, 201, 128),
                    (205, 104, 235, 128),
                    (239, 104, 251, 128),
                    (0, 0, 0, 0),
                ],
            ];
            for (index, (left, top, right, bottom)) in cards.into_iter().enumerate() {
                let (left, top, right, bottom) = (
                    usize::try_from(left).expect("Snap Layout card x is non-negative"),
                    usize::try_from(top).expect("Snap Layout card y is non-negative"),
                    usize::try_from(right).expect("Snap Layout card right edge is non-negative"),
                    usize::try_from(bottom).expect("Snap Layout card bottom edge is non-negative"),
                );
                // A restrained offset shadow lifts each layout card from the
                // translucent Mica surface without making the picker feel heavy.
                fill_rounded_panel_rect(
                    &mut pixels,
                    left + 1,
                    top + 2,
                    right + 1,
                    bottom + 2,
                    8,
                    [0, 0, 0, 72],
                );
                let selected = index == snap_layout_selected_index;
                let card_frame = if selected { accent } else { frame };
                fill_rounded_panel_rect(&mut pixels, left, top, right, bottom, 7, card_frame);
                fill_rounded_panel_rect(
                    &mut pixels,
                    left + 2,
                    top + 2,
                    right - 2,
                    bottom - 2,
                    5,
                    if selected {
                        [accent[0], accent[1], accent[2], 42]
                    } else {
                        background
                    },
                );
                // A faint top-edge reflection adds depth to the card while
                // preserving the restrained, translucent Mica treatment.
                fill_rounded_panel_rect(
                    &mut pixels,
                    left + 9,
                    top + 2,
                    right - 9,
                    top + 3,
                    1,
                    [255, 255, 255, 48],
                );
                for (zone_index, (zone_left, zone_top, zone_right, zone_bottom)) in
                    layouts[index].into_iter().enumerate()
                {
                    let (zone_left, zone_top, zone_right, zone_bottom) = (
                        usize::try_from(zone_left).expect("Snap Layout zone x is non-negative"),
                        usize::try_from(zone_top).expect("Snap Layout zone y is non-negative"),
                        usize::try_from(zone_right)
                            .expect("Snap Layout zone right edge is non-negative"),
                        usize::try_from(zone_bottom)
                            .expect("Snap Layout zone bottom edge is non-negative"),
                    );
                    if zone_right > zone_left && zone_bottom > zone_top {
                        // The first zone is the initial placement target.
                        // A faint accent underlay lifts it from the miniature
                        // before its solid surface is painted.
                        if zone_index == 0 {
                            fill_rounded_panel_rect(
                                &mut pixels,
                                zone_left - 1,
                                zone_top - 1,
                                zone_right + 1,
                                zone_bottom + 1,
                                4,
                                [accent[0], accent[1], accent[2], 72],
                            );
                        }
                        // Keep future Snap Assist areas quieter so the
                        // placement hierarchy is immediately legible.
                        let zone_color = if zone_index == 0 { accent } else { tile };
                        fill_rounded_panel_rect(
                            &mut pixels,
                            zone_left,
                            zone_top,
                            zone_right,
                            zone_bottom,
                            3,
                            zone_color,
                        );
                        // Hairline separators keep adjacent miniature zones
                        // distinct at a glance, especially in the 2×2 card.
                        fill_rounded_panel_rect(
                            &mut pixels,
                            zone_left,
                            zone_top,
                            zone_right,
                            zone_top + 1,
                            1,
                            [255, 255, 255, if zone_index == 0 { 112 } else { 64 }],
                        );
                    }
                }
            }
            // Compact captions sit in each card's lower strip.
            for (label, x, y) in [
                ("50/50", 42, 87),
                ("2:1", 126, 87),
                ("1:1:1", 206, 87),
                ("2+1", 42, 137),
                ("2×2", 126, 137),
                ("1+2+1", 206, 137),
            ] {
                draw_ui_text(&mut pixels, WIDTH, HEIGHT, label, x, y, 7.0, secondary_text)?;
            }
        }
        DesktopPanelKind::AppExpose => {
            draw_ui_text(
                &mut pixels,
                WIDTH,
                HEIGHT,
                SettingsText::OpenWindows.resolve(locale),
                24,
                38,
                13.0,
                primary_text,
            )?;
        }
        DesktopPanelKind::SystemSettings => {
            let foreground = primary_text;
            let surface = panel_surface;
            let border = subtle_border;
            fill_panel_rect(&mut pixels, 92, 48, 230, 82, surface);
            fill_panel_rect(&mut pixels, 92, 88, 230, 122, surface);
            fill_panel_rect(&mut pixels, 168, 58, 230, 82, border);
            fill_panel_rect(&mut pixels, 168, 88, 230, 112, border);
            if window_management.snap_enabled {
                fill_panel_rect(&mut pixels, 198, 62, 226, 78, accent);
                fill_panel_rect(
                    &mut pixels,
                    210,
                    64,
                    224,
                    76,
                    [accent_text[0], accent_text[1], accent_text[2], 255],
                );
            } else {
                fill_panel_rect(&mut pixels, 172, 62, 194, 78, surface);
            }
            if window_management.automatic_tiling_enabled[active_workspace] {
                fill_panel_rect(&mut pixels, 198, 92, 226, 108, accent);
                fill_panel_rect(
                    &mut pixels,
                    210,
                    94,
                    224,
                    106,
                    [accent_text[0], accent_text[1], accent_text[2], 255],
                );
            } else {
                fill_panel_rect(&mut pixels, 172, 92, 194, 108, surface);
            }
            draw_ui_text(
                &mut pixels,
                WIDTH,
                HEIGHT,
                SettingsText::WindowTitle.resolve(locale),
                92,
                40,
                12.0,
                foreground,
            )?;
            draw_ui_text(
                &mut pixels,
                WIDTH,
                HEIGHT,
                SettingsText::WindowManagement.resolve(locale),
                92,
                58,
                8.0,
                foreground,
            )?;
            draw_ui_text(
                &mut pixels,
                WIDTH,
                HEIGHT,
                SettingsText::SnapEnabled.resolve(locale),
                98,
                72,
                8.0,
                foreground,
            )?;
            draw_ui_text(
                &mut pixels,
                WIDTH,
                HEIGHT,
                SettingsText::AutomaticTilingEnabled.resolve(locale),
                98,
                102,
                8.0,
                foreground,
            )?;
            let workspace_label = format!(
                "{} {}",
                SettingsText::ActiveWorkspace.resolve(locale),
                active_workspace + 1
            );
            draw_ui_text(
                &mut pixels,
                WIDTH,
                HEIGHT,
                &workspace_label,
                98,
                132,
                7.0,
                foreground,
            )?;
        }
        DesktopPanelKind::EmojiPicker => {
            let foreground = primary_text;
            let secondary = secondary_text;
            let secondary_rgba = [secondary[0], secondary[1], secondary[2], 255];
            let border = subtle_border;
            let field = elevated_surface;
            draw_ui_text(
                &mut pixels,
                WIDTH,
                HEIGHT,
                "Emoji",
                24,
                34,
                13.0,
                foreground,
            )?;
            fill_panel_rect(&mut pixels, 22, 44, 234, 70, field);
            // The picker is a modal keyboard target while visible. A restrained
            // accent outline makes its search field's active focus explicit.
            let focus_accent = semantic_rgba(theme, SemanticColorRole::Focus);
            fill_panel_rect(&mut pixels, 22, 44, 234, 45, focus_accent);
            fill_panel_rect(&mut pixels, 22, 69, 234, 70, focus_accent);
            fill_panel_rect(&mut pixels, 22, 45, 23, 69, focus_accent);
            fill_panel_rect(&mut pixels, 233, 45, 234, 69, focus_accent);
            let language = locale.language_tag().split('-').next().unwrap_or("en");
            let query_placeholder = match language {
                "it" => "Cerca emoji",
                "de" => "Emoji suchen",
                "fr" => "Rechercher un emoji",
                "es" => "Buscar emoji",
                "pt" => "Pesquisar emoji",
                _ => "Search emoji",
            };
            // Keep the tail visible while typing so the insertion point
            // always corresponds to the text shown in the field.
            let visible_query: String =
                unicode_segmentation::UnicodeSegmentation::graphemes(emoji_query, true)
                    .rev()
                    .take(30)
                    .collect::<Vec<_>>()
                    .into_iter()
                    .rev()
                    .collect();
            let query_display = if emoji_query.is_empty() {
                query_placeholder.to_owned()
            } else {
                visible_query
            };
            draw_ui_text(
                &mut pixels,
                WIDTH,
                HEIGHT,
                &query_display,
                32,
                61,
                8.0,
                secondary,
            )?;
            // Keep the caret aligned with the visible grapheme tail and away
            // from the trailing clear affordance; no animation timer needed.
            if !emoji_query.is_empty() {
                let visible_graphemes =
                    unicode_segmentation::UnicodeSegmentation::graphemes(emoji_query, true)
                        .count()
                        .min(30);
                let caret_x = (32 + visible_graphemes as i32 * 5).min(207);
                fill_panel_rect(
                    &mut pixels,
                    caret_x as usize,
                    51,
                    (caret_x + 1) as usize,
                    64,
                    focus_accent,
                );
            }
            if !emoji_query.is_empty() {
                // A visible clear control makes search recovery discoverable
                // without requiring users to know the Backspace shortcut.
                fill_panel_rect(&mut pixels, 216, 50, 230, 64, field);
                fill_panel_rect(&mut pixels, 220, 54, 222, 56, secondary_rgba);
                fill_panel_rect(&mut pixels, 224, 54, 226, 56, secondary_rgba);
                fill_panel_rect(&mut pixels, 222, 56, 224, 58, secondary_rgba);
                fill_panel_rect(&mut pixels, 220, 58, 222, 60, secondary_rgba);
                fill_panel_rect(&mut pixels, 224, 58, 226, 60, secondary_rgba);
            }
            let results: Vec<_> =
                aurea_text_services::emoji::picker_page(emoji_query, emoji_category, emoji_recents)
                    .into_iter()
                    .map(|entry| entry.glyph)
                    .collect();
            let category_label =
                aurea_text_services::emoji::category_label(emoji_category, locale.language_tag());
            // Show a "recent" heading only when the visible twelve-cell
            // page can actually be filled by the recent history. Otherwise
            // the grid also contains catalog defaults, so keep the honest
            // category label while still placing recents first.
            let section_label =
                if emoji_query.is_empty() && emoji_category == "all" && emoji_recents.len() >= 12 {
                    match locale.language_tag().split('-').next().unwrap_or("en") {
                        "it" => "Usate di recente",
                        "de" => "Zuletzt verwendet",
                        "fr" => "Récemment utilisés",
                        "es" => "Usados recientemente",
                        "pt" => "Usados recentemente",
                        _ => "Recently used",
                    }
                } else {
                    category_label
                };
            // Compact category navigation: arrows remain mouse-operable and
            // the position indicator makes the active group discoverable.
            fill_panel_rect(&mut pixels, 18, 76, 40, 100, field);
            fill_panel_rect(&mut pixels, 216, 76, 238, 100, field);
            draw_ui_text(&mut pixels, WIDTH, HEIGHT, "<", 26, 92, 10.0, foreground)?;
            draw_ui_text(&mut pixels, WIDTH, HEIGHT, ">", 223, 92, 10.0, foreground)?;
            draw_ui_text(
                &mut pixels,
                WIDTH,
                HEIGHT,
                section_label,
                48,
                92,
                6.6,
                foreground,
            )?;
            let category_position = aurea_desktop_api::emoji::EMOJI_CATEGORIES
                .iter()
                .position(|category| category.id == emoji_category)
                .unwrap_or(0)
                + 1;
            let category_total = aurea_desktop_api::emoji::EMOJI_CATEGORIES.len();
            fill_panel_rect(&mut pixels, 188, 81, 189, 95, border);
            let position_label = format!("{category_position:02}/{category_total:02}");
            draw_ui_text(
                &mut pixels,
                WIDTH,
                HEIGHT,
                &position_label,
                193,
                92,
                5.0,
                secondary,
            )?;
            // Keep the hint limited to insertion until the verified Unicode
            // variant dataset is imported; do not advertise unavailable choices.
            let navigation_hint = match language {
                "it" => "Frecce: scegli · Invio: inserisci · Tab: categorie",
                "de" => "Pfeile: wählen · Enter: einfügen · Tab: Kategorien",
                "fr" => "Flèches : choisir · Entrée : insérer · Tab : catégories",
                "es" => "Flechas: elegir · Intro: insertar · Tab: categorías",
                "pt" => "Setas: escolher · Enter: inserir · Tab: categorias",
                _ => "Arrows: select · Enter: insert · Tab: categories",
            };
            use aurea_desktop_api::desktop_interaction::InputMethodAvailability;
            let input_status = match (language, input_availability) {
                ("it", InputMethodAvailability::Active) => "Pronto per inserire",
                ("it", InputMethodAvailability::Inactive) => "Seleziona un campo di testo",
                ("it", InputMethodAvailability::Unavailable) => "Inserimento non disponibile",
                ("de", InputMethodAvailability::Active) => "Bereit zum Einfügen",
                ("de", InputMethodAvailability::Inactive) => "Textfeld zum Einfügen auswählen",
                ("de", InputMethodAvailability::Unavailable) => "Einfügen nicht verfügbar",
                ("fr", InputMethodAvailability::Active) => "Prêt à insérer",
                ("fr", InputMethodAvailability::Inactive) => "Sélectionnez un champ de texte",
                ("fr", InputMethodAvailability::Unavailable) => "Insertion indisponible",
                ("es", InputMethodAvailability::Active) => "Listo para insertar",
                ("es", InputMethodAvailability::Inactive) => "Selecciona un campo de texto",
                ("es", InputMethodAvailability::Unavailable) => "Inserción no disponible",
                ("pt", InputMethodAvailability::Active) => "Pronto para inserir",
                ("pt", InputMethodAvailability::Inactive) => "Selecione um campo de texto",
                ("pt", InputMethodAvailability::Unavailable) => "Inserção indisponível",
                (_, InputMethodAvailability::Active) => "Ready to insert",
                (_, InputMethodAvailability::Inactive) => "Select a text field to insert",
                (_, InputMethodAvailability::Unavailable) => "Insertion unavailable",
            };
            let status_color = match input_availability {
                InputMethodAvailability::Active => semantic_rgb(theme, SemanticColorRole::Success),
                InputMethodAvailability::Inactive => secondary,
                InputMethodAvailability::Unavailable => {
                    semantic_rgb(theme, SemanticColorRole::Warning)
                }
            };
            draw_ui_text(
                &mut pixels,
                WIDTH,
                HEIGHT,
                input_status,
                20,
                143,
                5.2,
                status_color,
            )?;
            draw_ui_text(
                &mut pixels,
                WIDTH,
                HEIGHT,
                navigation_hint,
                20,
                153,
                4.8,
                secondary,
            )?;
            if results.is_empty() {
                let empty_label = match language {
                    "it" => "Nessuna emoji trovata",
                    "de" => "Keine Emoji gefunden",
                    "fr" => "Aucun emoji trouvé",
                    "es" => "No se encontraron emojis",
                    "pt" => "Nenhum emoji encontrado",
                    _ => "No matching emoji",
                };
                draw_ui_text(
                    &mut pixels,
                    WIDTH,
                    HEIGHT,
                    empty_label,
                    32,
                    124,
                    9.0,
                    secondary,
                )?;
            } else {
                for (index, glyph) in results
                    .iter()
                    .enumerate()
                    .skip((emoji_selected_index / 12) * 12)
                    .take(12)
                {
                    let page_index = index % 12;
                    let x = 28 + (page_index % 6) * 36;
                    let y = 116 + (page_index / 6) * 28;
                    if index == emoji_selected_index {
                        // Keep the selected cell legible without placing a
                        // saturated accent slab behind the emoji artwork.
                        let selection = semantic_rgba(theme, SemanticColorRole::SoftAccent);
                        let accent = semantic_rgba(theme, SemanticColorRole::PrimaryAccent);
                        fill_panel_rect(&mut pixels, x - 5, y - 18, x + 27, y + 5, selection);
                        fill_panel_rect(&mut pixels, x - 5, y - 18, x + 27, y - 17, accent);
                        fill_panel_rect(&mut pixels, x - 5, y + 4, x + 27, y + 5, accent);
                        fill_panel_rect(&mut pixels, x - 5, y - 17, x - 4, y + 4, accent);
                        fill_panel_rect(&mut pixels, x + 26, y - 17, x + 27, y + 4, accent);
                    }
                    let displayed_glyph = if index == emoji_selected_index {
                        aurea_text_services::emoji::variants(glyph)
                            .nth(emoji_selected_variant_index)
                            .map(|variant| variant.glyph)
                            .unwrap_or(glyph)
                    } else {
                        glyph
                    };
                    draw_ui_text(
                        &mut pixels,
                        WIDTH,
                        HEIGHT,
                        displayed_glyph,
                        x as i32,
                        y as i32,
                        16.0,
                        foreground,
                    )?;
                }
            }
        }
        DesktopPanelKind::ClipboardHistory => {
            // Dedicated close affordance in the panel header; it mirrors the
            // Dock badge toggle without requiring the pointer to leave the panel.
            fill_rounded_panel_rect(&mut pixels, 216, 22, 238, 42, 5, elevated_surface);
            draw_ui_text(&mut pixels, WIDTH, HEIGHT, "×", 223, 37, 10.0, primary_text)?;
            fill_rounded_panel_rect(&mut pixels, 174, 22, 210, 42, 5, elevated_surface);
            draw_ui_text(
                &mut pixels,
                WIDTH,
                HEIGHT,
                match locale.language_tag().split('-').next().unwrap_or("en") {
                    "it" => "Pulisci",
                    "de" => "Leeren",
                    "fr" => "Effacer",
                    "es" => "Borrar",
                    _ => "Clear",
                },
                181,
                35,
                5.5,
                secondary_text,
            )?;
            draw_ui_text(
                &mut pixels,
                WIDTH,
                HEIGHT,
                match locale.language_tag().split('-').next().unwrap_or("en") {
                    "it" => "Cronologia appunti",
                    "de" => "Zwischenablage",
                    "fr" => "Historique du presse-papiers",
                    "es" => "Historial del portapapeles",
                    _ => "Clipboard history",
                },
                24,
                38,
                11.0,
                primary_text,
            )?;
            fill_panel_rect(&mut pixels, 24, 48, 232, 49, subtle_border);
            draw_ui_text(
                &mut pixels,
                WIDTH,
                HEIGHT,
                match locale.language_tag().split('-').next().unwrap_or("en") {
                    "it" => "Elementi recenti",
                    "de" => "Zuletzt verwendet",
                    "fr" => "Éléments récents",
                    "es" => "Elementos recientes",
                    _ => "Recent items",
                },
                24,
                68,
                7.0,
                secondary_text,
            )?;
            if clipboard_history.entries.is_empty() {
                draw_ui_text(
                    &mut pixels,
                    WIDTH,
                    HEIGHT,
                    match locale.language_tag().split('-').next().unwrap_or("en") {
                        "it" => "Nessun elemento",
                        "de" => "Keine Einträge",
                        "fr" => "Aucun élément",
                        "es" => "Sin elementos",
                        _ => "No items yet",
                    },
                    32,
                    96,
                    8.0,
                    secondary_text,
                )?;
            } else {
                for (index, entry) in clipboard_history.entries.iter().skip(clipboard_history.scroll_offset).take(aurea_desktop_api::desktop_interaction::CLIPBOARD_HISTORY_VISIBLE_ROWS).enumerate() {
                    let top = 74 + index * 9;
                    let bottom = top + 8;
                    fill_rounded_panel_rect(
                        &mut pixels,
                        24,
                        top,
                        232,
                        bottom,
                        2,
                        if index % 2 == 0 { elevated_surface } else { panel_surface },
                    );
                    let language = locale.language_tag().split('-').next().unwrap_or("en");
                    let preview = if entry.contains_file_list() {
                        match language {
                            "it" => "File",
                            "de" => "Dateien",
                            "fr" => "Fichiers",
                            "es" => "Archivos",
                            _ => "Files",
                        }
                    } else {
                        entry.text_preview.as_deref().unwrap_or_else(|| {
                            let image = entry.mime_types.iter().any(|mime| mime.starts_with("image/"));
                            let text = entry.mime_types.iter().any(|mime| mime.starts_with("text/"));
                            match (image, text, language) {
                                (true, _, "it") => "Immagine",
                                (true, _, "de") => "Bild",
                                (true, _, "fr") => "Image",
                                (true, _, "es") => "Imagen",
                                (_, true, "it") => "Testo",
                                (_, true, "de") => "Text",
                                (_, true, "fr") => "Texte",
                                (_, true, "es") => "Texto",
                                (_, _, "it") => "Contenuto",
                                (_, _, "de") => "Inhalt",
                                (_, _, "fr") => "Contenu",
                                (_, _, "es") => "Contenido",
                                (true, _, _) => "Image",
                                (_, true, _) => "Text",
                                _ => "Content",
                            }
                        })
                    };
                    draw_ui_text(
                        &mut pixels,
                        WIDTH,
                        HEIGHT,
                        preview,
                        30,
                        (top + 6) as i32,
                        5.5,
                        primary_text,
                    )?;
                }
                // A compact scrollbar communicates both the retained history
                // depth and the current viewport without adding page controls.
                if clipboard_history.entries.len()
                    > aurea_desktop_api::desktop_interaction::CLIPBOARD_HISTORY_VISIBLE_ROWS
                {
                    let track_top = 74_usize;
                    let track_height = 72_usize;
                    let total = clipboard_history.entries.len();
                    let visible = aurea_desktop_api::desktop_interaction::CLIPBOARD_HISTORY_VISIBLE_ROWS;
                    let thumb_height = (track_height * visible / total).clamp(8, track_height);
                    let maximum_offset = total.saturating_sub(visible);
                    let thumb_travel = track_height.saturating_sub(thumb_height);
                    let thumb_top = track_top
                        + if maximum_offset == 0 {
                            0
                        } else {
                            thumb_travel * clipboard_history.scroll_offset.min(maximum_offset)
                                / maximum_offset
                        };
                    fill_rounded_panel_rect(
                        &mut pixels,
                        240,
                        track_top,
                        244,
                        track_top + track_height,
                        2,
                        subtle_border,
                    );
                    fill_rounded_panel_rect(
                        &mut pixels,
                        240,
                        thumb_top,
                        244,
                        thumb_top + thumb_height,
                        2,
                        accent,
                    );
                }
            }
        }
        DesktopPanelKind::ClipboardHistoryClearConfirmation => {
            fill_rounded_panel_rect(&mut pixels, 216, 22, 238, 42, 5, elevated_surface);
            draw_ui_text(&mut pixels, WIDTH, HEIGHT, "×", 223, 37, 10.0, primary_text)?;
            draw_ui_text(
                &mut pixels,
                WIDTH,
                HEIGHT,
                match locale.language_tag().split('-').next().unwrap_or("en") {
                    "it" => "Eliminare la cronologia?",
                    "de" => "Verlauf löschen?",
                    "fr" => "Effacer l’historique ?",
                    "es" => "¿Borrar el historial?",
                    _ => "Clear clipboard history?",
                },
                24,
                62,
                10.0,
                primary_text,
            )?;
            draw_ui_text(
                &mut pixels,
                WIDTH,
                HEIGHT,
                match locale.language_tag().split('-').next().unwrap_or("en") {
                    "it" => "Questa azione non può essere annullata",
                    "de" => "Diese Aktion kann nicht rückgängig gemacht werden",
                    "fr" => "Cette action est irréversible",
                    "es" => "Esta acción no se puede deshacer",
                    _ => "This action cannot be undone",
                },
                24,
                82,
                6.0,
                secondary_text,
            )?;
            fill_rounded_panel_rect(&mut pixels, 24, 112, 124, 138, 5, accent);
            fill_rounded_panel_rect(&mut pixels, 132, 112, 232, 138, 5, elevated_surface);
            draw_ui_text(
                &mut pixels,
                WIDTH,
                HEIGHT,
                match locale.language_tag().split('-').next().unwrap_or("en") {
                    "it" => "Elimina",
                    "de" => "Löschen",
                    "fr" => "Effacer",
                    "es" => "Borrar",
                    _ => "Clear",
                },
                55,
                129,
                7.0,
                accent_text,
            )?;
            draw_ui_text(
                &mut pixels,
                WIDTH,
                HEIGHT,
                match locale.language_tag().split('-').next().unwrap_or("en") {
                    "it" => "Annulla",
                    "de" => "Abbrechen",
                    "fr" => "Annuler",
                    "es" => "Cancelar",
                    _ => "Cancel",
                },
                160,
                129,
                7.0,
                primary_text,
            )?;
        }
        DesktopPanelKind::PowerConfirmation => {
            use aurea_desktop_api::power::{PowerAction, PowerRequestState};
            let foreground = primary_text;
            let secondary = secondary_text;
            let (title, question, confirm_label) = match power_confirmation {
                Some(request) => {
                    let (title, confirm_label) = match request.action {
                        PowerAction::Shutdown => (
                            SettingsText::ConfirmShutdown.resolve(locale),
                            SettingsText::PowerShutdown.resolve(locale),
                        ),
                        PowerAction::Restart => (
                            SettingsText::ConfirmRestart.resolve(locale),
                            SettingsText::PowerRestart.resolve(locale),
                        ),
                        PowerAction::Suspend => (
                            SettingsText::ConfirmSuspend.resolve(locale),
                            SettingsText::PowerSuspend.resolve(locale),
                        ),
                    };
                    let question = match request.state {
                        PowerRequestState::AwaitingConfirmation => {
                            SettingsText::ConfirmAction.resolve(locale)
                        }
                        PowerRequestState::Processing => {
                            SettingsText::PowerRequestPending.resolve(locale)
                        }
                        PowerRequestState::Accepted => {
                            SettingsText::PowerRequestAccepted.resolve(locale)
                        }
                        PowerRequestState::Cancelled => {
                            SettingsText::PowerRequestCancelled.resolve(locale)
                        }
                        PowerRequestState::Denied => {
                            SettingsText::PowerRequestDenied.resolve(locale)
                        }
                        PowerRequestState::Failed => {
                            SettingsText::PowerRequestFailed.resolve(locale)
                        }
                        PowerRequestState::Expired => {
                            SettingsText::PowerRequestExpired.resolve(locale)
                        }
                    };
                    (title, question, confirm_label)
                }
                None => (
                    SettingsText::Power.resolve(locale),
                    SettingsText::PowerUnavailable.resolve(locale),
                    SettingsText::PowerShutdown.resolve(locale),
                ),
            };
            // Spacious centered hierarchy: the Fluent glyph is composited as a
            // separate high-resolution element above this quiet neutral surface.
            draw_ui_text(&mut pixels, WIDTH, HEIGHT, title, 28, 82, 13.0, foreground)?;
            draw_ui_text(
                &mut pixels,
                WIDTH,
                HEIGHT,
                question,
                38,
                101,
                9.0,
                secondary,
            )?;
            if power_confirmation
                .is_some_and(|request| request.state == PowerRequestState::AwaitingConfirmation)
            {
                fill_panel_rect(&mut pixels, 24, 119, 124, 151, accent);
                fill_panel_rect(&mut pixels, 132, 119, 232, 151, elevated_surface);
                draw_ui_text(
                    &mut pixels,
                    WIDTH,
                    HEIGHT,
                    confirm_label,
                    56,
                    139,
                    10.0,
                    accent_text,
                )?;
                draw_ui_text(
                    &mut pixels,
                    WIDTH,
                    HEIGHT,
                    SettingsText::Cancel.resolve(locale),
                    160,
                    139,
                    10.0,
                    foreground,
                )?;
            }
        }
        DesktopPanelKind::ApplicationPermissionConsent | DesktopPanelKind::ContextMenu => {}
    }
    // The panel plate remains neutral; real application thumbnails are
    // composited above it by prepare_window_preview_artwork.
    ShmBufferSnapshot::from_rgba8(WIDTH as u32, HEIGHT as u32, pixels)
        .map_err(|error| format!("AureaOS overview panel is invalid: {error}"))
}
