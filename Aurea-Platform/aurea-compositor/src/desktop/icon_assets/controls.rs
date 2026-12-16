// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Theme-aware system symbols and Launcher artwork descriptors.

use aurea_desktop_api::desktop_interaction::PowerAction;

use super::{DesktopIconAssetDescriptor, DesktopIconTextureKey, DesktopTheme};

/// Resolves the pre-rasterized desktop context-menu artwork for the active theme.
pub(crate) fn desktop_context_menu_asset(theme: DesktopTheme) -> DesktopIconAssetDescriptor {
    let (theme_name, asset_id) = match theme {
        DesktopTheme::Light => ("light", "system:context-menu:light"),
        DesktopTheme::Dark => ("dark", "system:context-menu:dark"),
    };
    DesktopIconAssetDescriptor {
        key: DesktopIconTextureKey {
            asset_id,
            revision: 1,
            pixel_size: 256,
        },
        relative_path: format!("icons/generated/context-menu/context-menu-{theme_name}-256.rgba"),
    }
}

/// Resolves the Fluent System Settings symbol at the density required by an output.
pub(crate) fn fluent_settings_symbol_asset(
    theme: DesktopTheme,
    output_scale: f64,
) -> DesktopIconAssetDescriptor {
    let (theme_name, asset_id) = match theme {
        DesktopTheme::Light => ("light", "system:settings-symbol:light"),
        DesktopTheme::Dark => ("dark", "system:settings-symbol:dark"),
    };
    let pixel_size = match output_scale {
        scale if !scale.is_finite() || scale <= 1.0 => 24,
        scale if scale <= 1.5 => 36,
        scale if scale <= 2.0 => 48,
        _ => 72,
    };
    DesktopIconAssetDescriptor {
        key: DesktopIconTextureKey {
            asset_id,
            revision: 1,
            pixel_size,
        },
        relative_path: format!(
            "symbols/generated/settings/settings-regular-{theme_name}-{pixel_size}.rgba"
        ),
    }
}

/// Resolves the Fluent glyph carried by a complete application-menu row.
///
/// The row presentation owns semantic identity and visual state. The compositor
/// owns only theme/density selection and the generated runtime asset descriptor.
#[cfg(test)]
pub(crate) fn application_menu_row_symbol_asset(
    row: &aurea_human_interfaces::ApplicationDropdownRowPresentation,
    theme: DesktopTheme,
    output_scale: f64,
) -> DesktopIconAssetDescriptor {
    let variant = if row.visual_state.enabled && row.visual_state.checked {
        aurea_human_interfaces::SymbolVariant::Filled
    } else {
        row.item.symbol_variant
    };
    fluent_symbol_asset(row.item.symbol, variant, theme, output_scale)
}

/// Resolves a top-level application menu category glyph using the same catalog.
#[cfg(test)]
pub(crate) fn application_menu_category_symbol_asset(
    category: aurea_human_interfaces::MenuCategoryPresentation,
    variant: aurea_human_interfaces::SymbolVariant,
    theme: DesktopTheme,
    output_scale: f64,
) -> DesktopIconAssetDescriptor {
    fluent_symbol_asset(category.symbol, variant, theme, output_scale)
}

/// Resolves any retained Fluent semantic symbol to its generated RGBA8 runtime asset.
pub(crate) fn fluent_symbol_asset(
    symbol: aurea_human_interfaces::SymbolName,
    variant: aurea_human_interfaces::SymbolVariant,
    theme: DesktopTheme,
    output_scale: f64,
) -> DesktopIconAssetDescriptor {
    let source = symbol.source(variant);
    let source_filename = source
        .source_path
        .rsplit('/')
        .next()
        .and_then(|filename| filename.strip_suffix(".svg"))
        .unwrap_or("invalid-symbol");
    let (theme_name, revision) = match theme {
        DesktopTheme::Light => ("light", 1),
        DesktopTheme::Dark => ("dark", 2),
    };
    let pixel_size = match output_scale {
        scale if !scale.is_finite() || scale <= 1.0 => 24,
        scale if scale <= 1.5 => 36,
        scale if scale <= 2.0 => 48,
        _ => 72,
    };
    DesktopIconAssetDescriptor {
        key: DesktopIconTextureKey {
            asset_id: source.source_path,
            revision,
            pixel_size,
        },
        relative_path: format!(
            "symbols/generated/fluent-ui/{source_filename}-{theme_name}-{pixel_size}.rgba"
        ),
    }
}

/// Resolves one language-neutral Launcher power symbol for theme and output density.
pub(crate) fn launcher_power_action_asset(
    action: PowerAction,
    theme: DesktopTheme,
    output_scale: f64,
) -> DesktopIconAssetDescriptor {
    let (theme_name, asset_theme) = match theme {
        DesktopTheme::Light => ("light", "light"),
        DesktopTheme::Dark => ("dark", "dark"),
    };
    let action_name = action_name(action);
    let asset_id = match (action, asset_theme) {
        (PowerAction::Shutdown, "light") => "system:launcher-power:shutdown:light",
        (PowerAction::Shutdown, "dark") => "system:launcher-power:shutdown:dark",
        (PowerAction::Restart, "light") => "system:launcher-power:restart:light",
        (PowerAction::Restart, "dark") => "system:launcher-power:restart:dark",
        (PowerAction::Suspend, "light") => "system:launcher-power:suspend:light",
        (PowerAction::Suspend, "dark") => "system:launcher-power:suspend:dark",
        _ => unreachable!("theme mapping is exhaustive"),
    };
    let pixel_size = match output_scale {
        scale if !scale.is_finite() || scale <= 1.0 => 96,
        scale if scale <= 1.5 => 144,
        scale if scale <= 2.0 => 192,
        _ => 288,
    };
    DesktopIconAssetDescriptor {
        key: DesktopIconTextureKey {
            asset_id,
            revision: 1,
            pixel_size,
        },
        relative_path: format!(
            "symbols/generated/launcher-power-actions/launcher-power-{action_name}-{theme_name}-{pixel_size}.rgba"
        ),
    }
}

/// Resolves the large, unlabeled Fluent glyph used by the power confirmation surface.
pub(crate) fn power_confirmation_symbol_asset(
    action: PowerAction,
    theme: DesktopTheme,
) -> DesktopIconAssetDescriptor {
    let theme_name = match theme {
        DesktopTheme::Light => "light",
        DesktopTheme::Dark => "dark",
    };
    let action_name = action_name(action);
    let asset_id = match (action, theme) {
        (PowerAction::Shutdown, DesktopTheme::Light) => {
            "system:power-confirmation-symbol:shutdown:light"
        }
        (PowerAction::Shutdown, DesktopTheme::Dark) => {
            "system:power-confirmation-symbol:shutdown:dark"
        }
        (PowerAction::Restart, DesktopTheme::Light) => {
            "system:power-confirmation-symbol:restart:light"
        }
        (PowerAction::Restart, DesktopTheme::Dark) => {
            "system:power-confirmation-symbol:restart:dark"
        }
        (PowerAction::Suspend, DesktopTheme::Light) => {
            "system:power-confirmation-symbol:suspend:light"
        }
        (PowerAction::Suspend, DesktopTheme::Dark) => {
            "system:power-confirmation-symbol:suspend:dark"
        }
    };
    DesktopIconAssetDescriptor {
        key: DesktopIconTextureKey {
            asset_id,
            revision: 1,
            pixel_size: 192,
        },
        relative_path: format!(
            "symbols/generated/launcher-power-actions/confirmation-{action_name}-{theme_name}-192.rgba"
        ),
    }
}

const fn action_name(action: PowerAction) -> &'static str {
    match action {
        PowerAction::Shutdown => "shutdown",
        PowerAction::Restart => "restart",
        PowerAction::Suspend => "suspend",
    }
}

/// Resolves the low-relief Colosseum artwork for the Launcher surface.
pub(crate) fn colosseum_launcher_relief_asset(theme: DesktopTheme) -> DesktopIconAssetDescriptor {
    let (theme_name, asset_id) = match theme {
        DesktopTheme::Light => ("light", "system:colosseum-launcher-relief:light"),
        DesktopTheme::Dark => ("dark", "system:colosseum-launcher-relief:dark"),
    };
    DesktopIconAssetDescriptor {
        key: DesktopIconTextureKey {
            asset_id,
            revision: 1,
            pixel_size: 256,
        },
        relative_path: format!(
            "illustrations/generated/colosseum-launcher/colosseum-relief-{theme_name}-256.rgba"
        ),
    }
}
