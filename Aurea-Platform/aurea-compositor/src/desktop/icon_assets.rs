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

pub(crate) use applications::aurea_launcher_mark_asset;
pub(crate) use applications::aurea_terminal_application_symbol_asset;
pub(crate) use applications::aurea_terminal_application_symbol_asset;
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
mod tests {
    use super::{DesktopIconRasterSize, DesktopTrashState, PowerAction, desktop_icon_asset};
    use crate::desktop::DesktopTheme;
    use aurea_desktop_api::desktop::DesktopManager;

    #[test]
    fn resolves_context_menu_artwork_from_the_shared_human_interfaces_library() {
        let light = super::desktop_context_menu_asset(DesktopTheme::Light);
        let dark = super::desktop_context_menu_asset(DesktopTheme::Dark);

        assert_eq!(light.key.asset_id, "system:context-menu:light");
        assert_eq!(dark.key.asset_id, "system:context-menu:dark");
        assert_eq!(light.key.pixel_size, 256);
        assert_eq!(dark.key.pixel_size, 256);
        assert!(light.relative_path.ends_with("context-menu-light-256.rgba"));
        assert!(dark.relative_path.ends_with("context-menu-dark-256.rgba"));
    }

    #[test]
    fn terminal_symbol_uses_the_shared_64_logical_pixel_density_steps() {
        let cases = [
            (1.0, 64),
            (1.25, 96),
            (1.5, 96),
            (1.75, 128),
            (2.0, 128),
            (2.5, 192),
            (3.0, 192),
        ];
        for (scale, expected_size) in cases {
            let symbol = super::aurea_terminal_application_symbol_asset(DesktopTheme::Light, scale);
            assert_eq!(
                symbol.key.asset_id,
                "application:aurea-terminal:symbol:light"
            );
            assert_eq!(symbol.key.revision, 4);
            assert_eq!(symbol.key.pixel_size, expected_size);
            assert!(
                symbol
                    .relative_path
                    .ends_with(&format!("aurea-terminal-symbol-light-{expected_size}.rgba"))
            );
        }
    }

    #[test]
    fn launcher_mark_selects_bounded_density_variants() {
        let cases = [
            (1.0, 96),
            (1.25, 128),
            (1.5, 128),
            (1.75, 192),
            (2.0, 192),
            (2.5, 256),
            (3.0, 256),
        ];
        for (scale, expected_size) in cases {
            let asset = super::aurea_launcher_mark_asset(scale);
            assert_eq!(asset.key.pixel_size, expected_size);
            assert_eq!(
                asset.relative_path,
                format!("icons/generated/launcher/aureaos-launcher-symbol-{expected_size}.rgba")
            );
        }
    }

    #[test]
    fn resolves_fluent_settings_symbol_for_theme_and_output_density() {
        let cases = [
            (
                DesktopTheme::Light,
                1.0,
                24,
                "settings-regular-light-24.rgba",
            ),
            (
                DesktopTheme::Light,
                1.5,
                36,
                "settings-regular-light-36.rgba",
            ),
            (DesktopTheme::Dark, 2.0, 48, "settings-regular-dark-48.rgba"),
            (DesktopTheme::Dark, 3.0, 72, "settings-regular-dark-72.rgba"),
        ];

        for (theme, scale, expected_size, expected_path) in cases {
            let asset = super::fluent_settings_symbol_asset(theme, scale);
            assert_eq!(asset.key.pixel_size, expected_size);
            assert_eq!(
                asset.relative_path,
                format!("symbols/generated/settings/{expected_path}")
            );
        }
    }

    #[test]
    fn resolves_semantic_fluent_symbols_to_generated_assets() {
        use aurea_human_interfaces::{SymbolName, SymbolVariant};

        let cases = [
            (
                SymbolName::FolderOpen,
                SymbolVariant::Regular,
                DesktopTheme::Light,
                1.0,
                24,
                "ic_fluent_folder_open_24_regular-light-24.rgba",
                1,
            ),
            (
                SymbolName::FolderOpen,
                SymbolVariant::Filled,
                DesktopTheme::Dark,
                1.5,
                36,
                "ic_fluent_folder_open_24_filled-dark-36.rgba",
                2,
            ),
            (
                SymbolName::WindowClose,
                SymbolVariant::Regular,
                DesktopTheme::Dark,
                2.0,
                48,
                "ic_fluent_dismiss_24_regular-dark-48.rgba",
                2,
            ),
            (
                SymbolName::PreferencesSystem,
                SymbolVariant::Filled,
                DesktopTheme::Light,
                3.0,
                72,
                "ic_fluent_settings_24_filled-light-72.rgba",
                1,
            ),
        ];

        for (symbol, variant, theme, scale, pixels, filename, revision) in cases {
            let asset = super::fluent_symbol_asset(symbol, variant, theme, scale);
            assert_eq!(asset.key.asset_id, symbol.source(variant).source_path);
            assert_eq!(asset.key.revision, revision);
            assert_eq!(asset.key.pixel_size, pixels);
            assert_eq!(
                asset.relative_path,
                format!("symbols/generated/fluent-ui/{filename}")
            );
        }
    }

    #[test]
    fn fluent_symbol_density_falls_back_to_one_x_for_invalid_scale() {
        use aurea_human_interfaces::{SymbolName, SymbolVariant};

        for scale in [f64::NAN, f64::INFINITY, 0.0, -1.0] {
            let asset = super::fluent_symbol_asset(
                SymbolName::Folder,
                SymbolVariant::Regular,
                DesktopTheme::Light,
                scale,
            );
            assert_eq!(asset.key.pixel_size, 24);
            assert!(
                asset
                    .relative_path
                    .ends_with("ic_fluent_folder_24_regular-light-24.rgba")
            );
        }
    }

    #[test]
    fn launcher_power_controls_resolve_theme_and_output_density() {
        let cases = [
            (
                PowerAction::Shutdown,
                DesktopTheme::Light,
                1.0,
                "launcher-power-shutdown-light-96.rgba",
            ),
            (
                PowerAction::Restart,
                DesktopTheme::Dark,
                1.5,
                "launcher-power-restart-dark-144.rgba",
            ),
            (
                PowerAction::Suspend,
                DesktopTheme::Light,
                2.0,
                "launcher-power-suspend-light-192.rgba",
            ),
            (
                PowerAction::Suspend,
                DesktopTheme::Dark,
                3.0,
                "launcher-power-suspend-dark-288.rgba",
            ),
        ];
        for (action, theme, scale, filename) in cases {
            let asset = super::launcher_power_action_asset(action, theme, scale);
            assert!(asset.relative_path.ends_with(filename));
        }
    }

    #[test]
    fn resolves_every_approved_theme_and_trash_state() {
        let manager = DesktopManager::default();
        let trash = &manager.items()[0];

        for theme in [DesktopTheme::Light, DesktopTheme::Dark] {
            for state in [
                DesktopTrashState::Empty,
                DesktopTrashState::PartiallyFull,
                DesktopTrashState::Full,
            ] {
                let asset = desktop_icon_asset(trash, theme, state, 1.0)
                    .expect("Trash artwork must resolve");
                assert!(asset.relative_path.starts_with("icons/generated/trash/"));
                assert!(asset.relative_path.ends_with("-64.rgba"));
                assert_eq!(asset.key.pixel_size, 64);
                assert_eq!(asset.key.revision, 1);
            }
        }
    }

    #[test]
    fn selects_the_requested_raster_density() {
        let manager = DesktopManager::default();
        let trash = &manager.items()[0];
        let asset =
            desktop_icon_asset(trash, DesktopTheme::Dark, DesktopTrashState::Empty, 3.0).unwrap();

        assert_eq!(asset.key.pixel_size, 192);
        assert!(asset.relative_path.ends_with("trash-dark-empty-192.rgba"));
    }

    #[test]
    fn selects_the_smallest_raster_that_covers_fractional_output_scale() {
        assert_eq!(
            DesktopIconRasterSize::for_scale(1.0),
            DesktopIconRasterSize::OneX
        );
        assert_eq!(
            DesktopIconRasterSize::for_scale(1.25),
            DesktopIconRasterSize::OneAndHalfX
        );
        assert_eq!(
            DesktopIconRasterSize::for_scale(1.5),
            DesktopIconRasterSize::OneAndHalfX
        );
        assert_eq!(
            DesktopIconRasterSize::for_scale(1.75),
            DesktopIconRasterSize::TwoX
        );
        assert_eq!(
            DesktopIconRasterSize::for_scale(2.0),
            DesktopIconRasterSize::TwoX
        );
        assert_eq!(
            DesktopIconRasterSize::for_scale(2.5),
            DesktopIconRasterSize::ThreeX
        );
        assert_eq!(
            DesktopIconRasterSize::for_scale(f64::NAN),
            DesktopIconRasterSize::OneX
        );
    }

    #[test]
    fn snapshot_validation_rejects_incorrect_rgba_byte_count() {
        let manager = DesktopManager::default();
        let asset = desktop_icon_asset(
            &manager.items()[0],
            DesktopTheme::Light,
            DesktopTrashState::Empty,
            1.0,
        )
        .unwrap();

        assert!(asset.snapshot(&[0; 4]).is_err());
    }
}
