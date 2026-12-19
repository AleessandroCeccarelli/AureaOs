// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Maps desktop model entries to approved, pre-rasterized icon assets.

use crate::render::shm_buffer::{ShmBufferError, ShmBufferSnapshot};

use super::DesktopTheme;

mod applications;
mod controls;
mod items;

pub(crate) use applications::{application_icon_asset, aurea_launcher_mark_asset};
#[cfg(test)]
pub(crate) use applications::aurea_terminal_application_asset;
#[cfg(test)]
pub(crate) use controls::{
    application_menu_category_symbol_asset, application_menu_row_symbol_asset,
};
pub(crate) use controls::{
    colosseum_launcher_relief_asset, desktop_context_menu_asset, fluent_settings_symbol_asset,
    fluent_symbol_asset, launcher_power_action_asset, power_confirmation_symbol_asset,
};
pub(crate) use items::desktop_icon_asset;

/// Stable identity for one rasterized desktop artwork variant.
///
/// Revision changes when approved pixel content changes; pixel size distinguishes
/// scale-specific variants. This key belongs to the desktop model boundary, not OpenGL ES.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct DesktopIconTextureKey {
    pub(crate) asset_id: &'static str,
    pub(crate) revision: u64,
    pub(crate) pixel_size: u32,
}

/// Raster sizes generated for a 64-logical-pixel desktop icon.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DesktopIconRasterSize {
    OneX,
    OneAndHalfX,
    TwoX,
    ThreeX,
}

impl DesktopIconRasterSize {
    /// Chooses the smallest approved raster that does not undersample the output.
    pub(crate) fn for_scale(scale: f64) -> Self {
        if !scale.is_finite() || scale <= 1.0 {
            Self::OneX
        } else if scale <= 1.5 {
            Self::OneAndHalfX
        } else if scale <= 2.0 {
            Self::TwoX
        } else {
            Self::ThreeX
        }
    }

    pub(crate) const fn pixels(self) -> u32 {
        match self {
            Self::OneX => 64,
            Self::OneAndHalfX => 96,
            Self::TwoX => 128,
            Self::ThreeX => 192,
        }
    }
}

/// A canonical generated asset and the identity used by the OpenGL ES cache.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct DesktopIconAssetDescriptor {
    pub(crate) key: DesktopIconTextureKey,
    pub(crate) relative_path: String,
}

impl DesktopIconAssetDescriptor {
    /// Validates generated RGBA8 bytes and creates the cache request snapshot.
    pub(crate) fn snapshot(
        &self,
        rgba8: &[u8],
    ) -> Result<(DesktopIconTextureKey, ShmBufferSnapshot), ShmBufferError> {
        let snapshot = ShmBufferSnapshot::from_rgba8(
            self.key.pixel_size,
            self.key.pixel_size,
            rgba8.to_vec(),
        )?;
        Ok((self.key, snapshot))
    }
}

#[cfg(test)]
use aurea_desktop_api::desktop::DesktopTrashState;
#[cfg(test)]
use aurea_desktop_api::desktop_interaction::PowerAction;

#[cfg(test)]
#[path = "../../tests/unit/desktop/icon_assets_tests.rs"]
mod tests;
