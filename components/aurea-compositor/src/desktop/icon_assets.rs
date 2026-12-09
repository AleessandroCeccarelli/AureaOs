// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Maps desktop model entries to approved, pre-rasterized icon assets.

use aurea_desktop_api::desktop::{DesktopItem, DesktopItemKind, DesktopTrashState};
use aurea_desktop_api::desktop_interaction::PowerAction;

use crate::render::shm_buffer::{ShmBufferError, ShmBufferSnapshot};

use super::DesktopTheme;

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


/// Resolves the approved Aurea Terminal application tile for Launcher/catalog use.
pub(crate) fn aurea_terminal_application_icon_asset(output_scale: f64) -> DesktopIconAssetDescriptor {
    let pixel_size = match output_scale {
        scale if !scale.is_finite() || scale <= 1.0 => 96,
        scale if scale <= 1.5 => 128,
        scale if scale <= 2.0 => 192,
        _ => 256,
    };
    DesktopIconAssetDescriptor {
        key: DesktopIconTextureKey {
            asset_id: "application:aurea-terminal:icon",
            revision: 1,
            pixel_size,
        },
        relative_path: format!("icons/generated/applications/aurea-terminal-icon-{pixel_size}.rgba"),
    }
}

/// Resolves the matching transparent Aurea Terminal symbol for compact UI surfaces.
pub(crate) fn aurea_terminal_application_symbol_asset(output_scale: f64) -> DesktopIconAssetDescriptor {
    let pixel_size = match output_scale {
        scale if !scale.is_finite() || scale <= 1.0 => 24,
        scale if scale <= 1.5 => 36,
        scale if scale <= 2.0 => 48,
        _ => 72,
    };
    DesktopIconAssetDescriptor {
        key: DesktopIconTextureKey {
            asset_id: "application:aurea-terminal:symbol",
            revision: 1,
            pixel_size,
        },
        relative_path: format!("icons/generated/applications/aurea-terminal-symbol-{pixel_size}.rgba"),
    }
}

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

/// Resolves the approved Trash artwork for the current appearance and contents.
///
/// Other item kinds deliberately return no asset until their canonical artwork
/// has been approved and added to the generated asset pipeline.
pub(crate) fn desktop_icon_asset(
    item: &DesktopItem,
    theme: DesktopTheme,
    trash_contents: DesktopTrashState,
    output_scale: f64,
) -> Option<DesktopIconAssetDescriptor> {
    if !matches!(item.kind(), DesktopItemKind::Trash) {
        return None;
    }

    let (theme_name, state_name, asset_id) = match (theme, trash_contents) {
        (DesktopTheme::Light, DesktopTrashState::Empty) => {
            ("light", "empty", "system:trash:light:empty")
        }
        (DesktopTheme::Light, DesktopTrashState::PartiallyFull) => {
            ("light", "half", "system:trash:light:half")
        }
        (DesktopTheme::Light, DesktopTrashState::Full) => {
            ("light", "full", "system:trash:light:full")
        }
        (DesktopTheme::Dark, DesktopTrashState::Empty) => {
            ("dark", "empty", "system:trash:dark:empty")
        }
        (DesktopTheme::Dark, DesktopTrashState::PartiallyFull) => {
            ("dark", "half", "system:trash:dark:half")
        }
        (DesktopTheme::Dark, DesktopTrashState::Full) => ("dark", "full", "system:trash:dark:full"),
    };

    let pixel_size = DesktopIconRasterSize::for_scale(output_scale).pixels();
    Some(DesktopIconAssetDescriptor {
        key: DesktopIconTextureKey {
            asset_id,
            revision: 1,
            pixel_size,
        },
        relative_path: format!(
            "icons/generated/trash/trash-{theme_name}-{state_name}-{pixel_size}.rgba"
        ),
    })
}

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
    fn terminal_application_icon_and_symbol_select_bounded_density_variants() {
        let cases = [(1.0, 96, 24), (1.25, 128, 36), (1.75, 192, 48), (2.5, 256, 72)];
        for (scale, tile_size, symbol_size) in cases {
            let tile = super::aurea_terminal_application_icon_asset(scale);
            let symbol = super::aurea_terminal_application_symbol_asset(scale);
            assert_eq!(tile.key.asset_id, "application:aurea-terminal:icon");
            assert_eq!(symbol.key.asset_id, "application:aurea-terminal:symbol");
            assert_eq!(tile.key.pixel_size, tile_size);
            assert_eq!(symbol.key.pixel_size, symbol_size);
            assert!(tile.relative_path.ends_with(&format!("aurea-terminal-icon-{tile_size}.rgba")));
            assert!(symbol.relative_path.ends_with(&format!("aurea-terminal-symbol-{symbol_size}.rgba")));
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
