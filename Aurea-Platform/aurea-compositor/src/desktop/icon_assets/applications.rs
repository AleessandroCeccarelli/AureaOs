// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Application identity artwork and original AureaOS launcher mark resolution.

use super::{
    DesktopIconAssetDescriptor, DesktopIconRasterSize, DesktopIconTextureKey, DesktopTheme,
};

/// Resolves the original AureaOS launcher mark at the density required by an output.
pub(crate) fn aurea_launcher_mark_asset(output_scale: f64) -> DesktopIconAssetDescriptor {
    let pixel_size = match output_scale {
        scale if !scale.is_finite() || scale <= 1.0 => 96,
        scale if scale <= 1.5 => 128,
        scale if scale <= 2.0 => 192,
        _ => 256,
    };
    DesktopIconAssetDescriptor {
        key: DesktopIconTextureKey {
            asset_id: "system:aureaos-launcher-mark",
            revision: 1,
            pixel_size,
        },
        relative_path: format!(
            "icons/generated/launcher/aureaos-launcher-symbol-{pixel_size}.rgba"
        ),
    }
}

/// Resolves the canonical first-party Aurea Terminal symbol for the active theme.
pub(crate) fn aurea_terminal_application_asset(
    theme: DesktopTheme,
    output_scale: f64,
) -> DesktopIconAssetDescriptor {
    let pixel_size = DesktopIconRasterSize::for_scale(output_scale).pixels();
    let theme_name = match theme {
        DesktopTheme::Light => "light",
        DesktopTheme::Dark => "dark",
    };
    DesktopIconAssetDescriptor {
        key: DesktopIconTextureKey {
            asset_id: "application:aurea-terminal",
            revision: 1,
            pixel_size,
        },
        relative_path: format!(
            "icons/generated/applications/aurea-terminal-symbol-{theme_name}-{pixel_size}.rgba"
        ),
    }
}
