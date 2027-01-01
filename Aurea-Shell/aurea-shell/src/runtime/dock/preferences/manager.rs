// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2026 Alessandro Ceccarelli

//! Owns loading and persistence of Dock user preferences.

use crate::dock_preferences_store::{DockPreferences, DockPreferencesStore};
use crate::desktop::{DockDisplayScope, DockMode};

/// Coordinates the existing canonical Dock preferences store.
pub(super) struct DockPreferencesManager {
    store: DockPreferencesStore,
}

impl DockPreferencesManager {
    pub(super) fn new() -> std::io::Result<Self> {
        Ok(Self {
            store: DockPreferencesStore::new()?,
        })
    }

    pub(super) fn load(&self) -> std::io::Result<DockPreferences> {
        self.store.load()
    }

    pub(super) fn save(
        &self,
        mode: DockMode,
        display_scope: DockDisplayScope,
        window_previews_enabled: bool,
        favorite_desktop_entry_ids: Vec<String>,
    ) -> std::io::Result<()> {
        self.store.save(DockPreferences {
            mode,
            display_scope,
            window_previews_enabled,
            favorite_desktop_entry_ids,
        })
    }
}
