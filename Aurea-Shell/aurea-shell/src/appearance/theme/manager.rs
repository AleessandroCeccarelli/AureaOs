// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2027 Alessandro Ceccarelli

//! Owns the lifecycle and persistence of the user's theme preference.

use std::sync::Mutex;

use aurea_desktop_api::appearance::{AppearanceController, AppearanceSnapshot, ThemePreference};

use super::{resolver::apply_preference, store::ThemePreferenceStore};

pub(crate) struct ThemeManager {
    store: ThemePreferenceStore,
    preference: Mutex<ThemePreference>,
}

impl ThemeManager {
    pub(crate) fn start() -> Result<Self, String> {
        let store = ThemePreferenceStore::for_current_user()
            .map_err(|error| format!("appearance preference store unavailable: {error}"))?;
        let preference = store.load()
            .map_err(|error| format!("appearance preference could not be read: {error}"))?
            .unwrap_or_default();
        Ok(Self { store, preference: Mutex::new(preference) })
    }

    pub(crate) fn initialize(&self, appearance: &AppearanceController) {
        let preference = self.preference();
        let snapshot = apply_preference(appearance.snapshot(), preference);
        let _ = appearance.publish(snapshot);
    }

    pub(crate) fn set(
        &self,
        appearance: &AppearanceController,
        preference: ThemePreference,
    ) -> Result<bool, String> {
        let mut current = self.preference.lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        self.store.save(preference)
            .map_err(|error| format!("appearance preference could not be saved: {error}"))?;
        *current = preference;
        let snapshot: AppearanceSnapshot = apply_preference(appearance.snapshot(), preference);
        Ok(appearance.publish(snapshot))
    }

    pub(crate) fn preference(&self) -> ThemePreference {
        *self.preference.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}
