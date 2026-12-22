// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Preloading approved static desktop artwork before frame presentation.

use super::*;
use aurea_human_interfaces::{SymbolName, SymbolVariant};

impl SmithayDrmOutput {
    pub(in crate::drm::smithay_output) fn preload_static_desktop_artwork(&mut self) {
        let root = std::env::var_os("AUREA_HUMAN_INTERFACES_ROOT")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("/usr/share/aureaos/human-interfaces"));
        let manager = aurea_desktop_api::desktop::DesktopManager::default();
        let Some(trash) = manager.items().iter().find(|item| {
            matches!(
                item.kind(),
                aurea_desktop_api::desktop::DesktopItemKind::Trash
            )
        }) else {
            return;
        };

        for scale in [1.0, 1.5, 2.0, 3.0] {
            let descriptor = aurea_launcher_mark_asset(scale);
            self.preload_asset_snapshot(&root, &descriptor);
        }

        for theme in [DesktopTheme::Light, DesktopTheme::Dark] {
            self.preload_aaib_application_icons(&root, theme);
            let relief = colosseum_launcher_relief_asset(theme);
            self.preload_asset_snapshot(&root, &relief);
            for state in [
                DesktopTrashState::Empty,
                DesktopTrashState::PartiallyFull,
                DesktopTrashState::Full,
            ] {
                for scale in [1.0, 1.25, 1.75, 2.5] {
                    if let Some(descriptor) = desktop_icon_asset(trash, theme, state, scale) {
                        self.preload_asset_snapshot(&root, &descriptor);
                    }
                }
            }

            for scale in [1.0, 1.5, 2.0, 3.0] {
                let descriptor = fluent_settings_symbol_asset(theme, scale);
                self.preload_asset_snapshot(&root, &descriptor);
            }

            for action in [
                PowerAction::Shutdown,
                PowerAction::Restart,
                PowerAction::Suspend,
            ] {
                for scale in [1.0, 1.5, 2.0, 3.0] {
                    let descriptor = launcher_power_action_asset(action, theme, scale);
                    self.preload_asset_snapshot(&root, &descriptor);
                }
            }

            for action in [
                PowerAction::Shutdown,
                PowerAction::Restart,
                PowerAction::Suspend,
            ] {
                let descriptor = power_confirmation_symbol_asset(action, theme);
                self.preload_asset_snapshot(&root, &descriptor);
            }

            let descriptor = desktop_context_menu_asset(theme);
            self.preload_asset_snapshot(&root, &descriptor);

            // Preload the complete semantic icon set referenced by the
            // shared MenuCommandPresentation catalog. This keeps first-party
            // context menus deterministic without loading the entire Fluent set.
            // The Dock's fixed System Area uses only centrally registered
            // Human Interfaces symbols. Preload both radio states and activity
            // glyphs so opening the controls never causes first-use disk I/O.
            for symbol in [
                SymbolName::Accessibility,
                SymbolName::Bluetooth,
                SymbolName::BluetoothSearching,
                SymbolName::Clock,
                SymbolName::NetworkWireless,
                SymbolName::NetworkCheck,
                SymbolName::AudioVolume,
                SymbolName::AudioVolumeMute,
                SymbolName::DocumentNew,
                SymbolName::FolderOpen,
                SymbolName::DocumentSave,
                SymbolName::WindowClose,
                SymbolName::Edit,
                SymbolName::EditCut,
                SymbolName::EditCopy,
                SymbolName::Clipboard,
                SymbolName::Apps,
                SymbolName::SystemSearch,
                SymbolName::SystemRestart,
                SymbolName::ZoomIn,
                SymbolName::ZoomOut,
                SymbolName::View,
                SymbolName::Location,
                SymbolName::Window,
                SymbolName::WindowMinimize,
                SymbolName::WindowMaximize,
                SymbolName::ViewGrid,
                SymbolName::InputKeyboard,
                SymbolName::HelpQuestion,
                SymbolName::Info,
                SymbolName::EditDelete,
                SymbolName::FolderNew,
                SymbolName::Share,
                SymbolName::InsertLink,
                SymbolName::Starred,
                SymbolName::Printer,
                SymbolName::Code,
                SymbolName::Archive,
                SymbolName::DriveHarddisk,
                SymbolName::DriveRemovableMedia,
                SymbolName::Image,
                SymbolName::PreferencesSystem,
                SymbolName::AppStore,
                SymbolName::Folder,
                SymbolName::Globe,
                SymbolName::Mail,
                SymbolName::Desktop,
                SymbolName::DisplayBrightness,
                SymbolName::Airplane,
                SymbolName::DoNotDisturb,
                SymbolName::DisplayBrightnessLow,
                SymbolName::AudioVolumeLow,
            ] {
                for scale in [1.0, 1.5, 2.0, 3.0] {
                    let descriptor =
                        fluent_symbol_asset(symbol, SymbolVariant::Regular, theme, scale);
                    self.preload_asset_snapshot(&root, &descriptor);
                }
            }
        }
    }

    fn preload_aaib_application_icons(&mut self, root: &std::path::Path, theme: DesktopTheme) {
        let applications_root = root.join("icons/applications");
        let Ok(entries) = std::fs::read_dir(applications_root) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_dir() {
                continue;
            }
            let Some(desktop_id) = entry.file_name().to_str().map(str::to_owned) else {
                continue;
            };
            for scale in [1.0, 1.5, 2.0, 3.0] {
                if let Some(descriptor) = application_icon_asset(&desktop_id, theme, scale) {
                    self.preload_asset_snapshot(root, &descriptor);
                }
            }
        }
    }

    fn preload_asset_snapshot(
        &mut self,
        root: &std::path::Path,
        descriptor: &crate::desktop::DesktopIconAssetDescriptor,
    ) {
        let key = descriptor.key;
        if self.desktop_artwork_snapshots.contains_key(&key) {
            return;
        }
        let snapshot = match load_desktop_icon_snapshot(root, descriptor) {
            Ok((_, snapshot)) => Some(snapshot),
            Err(error) => {
                eprintln!("AureaOS: desktop artwork unavailable: {error}");
                None
            }
        };
        self.desktop_artwork_snapshots.insert(key, snapshot);
    }
}
