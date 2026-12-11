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

            // Only preload symbols used by the desktop context menu. The full
            // curated Fluent catalog is generated offline but never bulk-loaded
            // into every output's GPU cache.
            for symbol in [
                // Desktop background actions.
                SymbolName::FolderNew,
                SymbolName::Image,
                SymbolName::PreferencesSystem,
                // File selection primary strip and secondary sections.
                SymbolName::EditCut,
                SymbolName::EditCopy,
                SymbolName::Edit,
                SymbolName::Share,
                SymbolName::EditDelete,
                SymbolName::FolderOpen,
                SymbolName::Apps,
                SymbolName::InsertLink,
                SymbolName::Starred,
                SymbolName::Printer,
                SymbolName::Code,
                SymbolName::Archive,
                SymbolName::Info,
            ] {
                for scale in [1.0, 1.5, 2.0, 3.0] {
                    let descriptor =
                        fluent_symbol_asset(symbol, SymbolVariant::Regular, theme, scale);
                    self.preload_asset_snapshot(&root, &descriptor);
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
