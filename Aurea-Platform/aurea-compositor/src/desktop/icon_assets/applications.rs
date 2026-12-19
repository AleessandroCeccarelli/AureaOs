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

/// Resolves an AAIB application symbol for the active theme and output density.
///
/// `desktop_id` is the canonical reverse-DNS identity without the `.desktop`
/// suffix. The generated runtime path mirrors the installed AAIB bundle layout.
pub(crate) fn application_icon_asset(
    desktop_id: &str,
    theme: DesktopTheme,
    output_scale: f64,
) -> Option<DesktopIconAssetDescriptor> {
    if desktop_id.is_empty()
        || desktop_id.len() > 255
        || !desktop_id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'-' | b'_'))
    {
        return None;
    }
    let pixel_size = DesktopIconRasterSize::for_scale(output_scale).pixels();
    let theme_name = match theme {
        DesktopTheme::Light => "light",
        DesktopTheme::Dark => "dark",
    };
    // Stable per-application texture identity without allocating dynamic keys.
    let revision = desktop_id
        .bytes()
        .fold(0xcbf29ce484222325_u64, |hash, byte| {
            (hash ^ u64::from(byte)).wrapping_mul(0x100000001b3)
        });
    Some(DesktopIconAssetDescriptor {
        key: DesktopIconTextureKey {
            asset_id: "application:aaib",
            revision,
            pixel_size,
        },
        relative_path: format!(
            "icons/applications/{desktop_id}/generated/{theme_name}-{pixel_size}.rgba"
        ),
    })
}

/// Resolves the currently staged first-party Terminal RGBA export.
#[cfg(test)]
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
