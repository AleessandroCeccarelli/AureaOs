// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Localized desktop context-menu labels and their cache identity.

use super::*;

pub(crate) fn context_menu_labels_key(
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

pub(crate) fn context_menu_labels_snapshot(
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
