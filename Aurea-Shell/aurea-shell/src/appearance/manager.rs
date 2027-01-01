// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2027 Alessandro Ceccarelli

//! Session-owned appearance policy coordination.

use std::sync::{Arc, Mutex};

use aurea_desktop_api::appearance::{
    AppearanceController, AppearanceSnapshot, ColorScheme, ThemePreference,
    typography::{FontFamilyPreference, TypographyController, TypographySnapshot},
};
use aurea_text_services::FontServices;

use super::{
    preferences_store::AppearancePreferencesStore,
    store::TypographyPreferencesStore,
};

/// Owns the effective system appearance and typography preferences for one user session.
///
/// Applications receive resolved providers. Catalog enumeration, preference
/// validation and persistence remain inside this manager.
pub struct AppearanceManager {
    fonts: FontServices,
    store: TypographyPreferencesStore,
    appearance_store: AppearancePreferencesStore,
    theme_preference: Mutex<ThemePreference>,
    typography: TypographyController,
}

impl AppearanceManager {
    /// Loads persisted preferences and resolves typography against the current
    /// AureaOS catalog. An unavailable saved family safely falls back to the
    /// catalog's primary family without rewriting the user's stored choice.
    pub fn start(fonts: FontServices) -> Result<Self, String> {
        let store = TypographyPreferencesStore::for_current_user()
            .map_err(|error| format!("typography preference store unavailable: {error}"))?;
        let preference = store
            .load()
            .map_err(|error| format!("typography preference could not be read: {error}"))?
            .unwrap_or_default();

        let appearance_store = AppearancePreferencesStore::for_current_user()
            .map_err(|error| format!("appearance preference store unavailable: {error}"))?;
        let theme_preference = appearance_store
            .load()
            .map_err(|error| format!("appearance preference could not be read: {error}"))?
            .unwrap_or_default();

        let snapshot = resolve_snapshot(&fonts, preference, 1)?;
        Ok(Self {
            fonts,
            store,
            appearance_store,
            theme_preference: Mutex::new(theme_preference),
            typography: TypographyController::new(snapshot),
        })
    }

    /// Returns the read-only typography provider shared with applications.
    pub fn typography_provider(&self) -> Arc<dyn aurea_desktop_api::appearance::typography::TypographyProvider> {
        Arc::new(self.typography.clone())
    }

    /// Applies the persisted theme preference to the canonical appearance
    /// publisher. System mode preserves the currently resolved scheme because
    /// environmental/system theme resolution is owned by its separate provider.
    pub fn initialize_appearance(&self, appearance: &AppearanceController) {
        let mut snapshot = appearance.snapshot();
        let preference = *self.theme_preference.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        snapshot.preference = preference;
        snapshot.color_scheme = match preference {
            ThemePreference::System => snapshot.color_scheme,
            ThemePreference::Light => ColorScheme::Light,
            ThemePreference::Dark => ColorScheme::Dark,
        };
        let _ = appearance.publish(snapshot);
    }

    /// Persists and publishes a theme preference. System mode deliberately
    /// retains the current effective scheme rather than guessing an environment.
    pub fn set_theme_preference(
        &self,
        appearance: &AppearanceController,
        preference: ThemePreference,
    ) -> Result<bool, String> {
        let mut current = self.theme_preference.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        self.appearance_store
            .save(preference)
            .map_err(|error| format!("appearance preference could not be saved: {error}"))?;
        *current = preference;

        let mut snapshot = appearance.snapshot();
        snapshot.preference = preference;
        snapshot.color_scheme = match preference {
            ThemePreference::System => snapshot.color_scheme,
            ThemePreference::Light => ColorScheme::Light,
            ThemePreference::Dark => ColorScheme::Dark,
        };
        Ok(appearance.publish(snapshot))
    }

    /// Returns the persisted user theme preference.
    pub fn theme_preference(&self) -> ThemePreference {
        *self.theme_preference.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Changes the user font preference only after validating it against the
    /// current AureaOS catalog and successfully persisting it.
    pub fn set_font_family_preference(
        &self,
        preference: FontFamilyPreference,
    ) -> Result<bool, String> {
        if let FontFamilyPreference::Family(requested) = &preference {
            let catalog = self.fonts.snapshot()
                .map_err(|error| format!("AureaOS font catalog unavailable: {error:?}"))?;
            let exists = catalog.families().iter()
                .any(|family| family.eq_ignore_ascii_case(requested.trim()));
            if !exists {
                return Err("requested font family is not installed in the AureaOS catalog".to_owned());
            }
        }
        let current = self.typography.snapshot();
        let next = resolve_snapshot(
            &self.fonts,
            preference.clone(),
            current.generation.saturating_add(1),
        )?;
        self.store
            .save(&preference)
            .map_err(|error| format!("typography preference could not be saved: {error}"))?;
        Ok(self.typography.publish(next))
    }

    /// Returns the currently resolved typography snapshot.
    pub fn typography_snapshot(&self) -> TypographySnapshot {
        self.typography.snapshot()
    }
}

fn resolve_snapshot(
    fonts: &FontServices,
    preference: FontFamilyPreference,
    generation: u64,
) -> Result<TypographySnapshot, String> {
    let catalog = fonts
        .snapshot()
        .map_err(|error| format!("AureaOS font catalog unavailable: {error:?}"))?;
    let families = catalog.families();
    let primary = catalog
        .primary_face()
        .map(|face| face.info().family.clone())
        .ok_or_else(|| "AureaOS font catalog has no primary face".to_owned())?;
    let (resolved_preference, family_name) = match preference {
        FontFamilyPreference::SystemDefault => (FontFamilyPreference::SystemDefault, primary),
        FontFamilyPreference::Family(requested) => {
            if requested.trim().is_empty() {
                return Err("font family name must not be empty".to_owned());
            }
            match families
                .into_iter()
                .find(|family| family.eq_ignore_ascii_case(requested.trim()))
            {
                Some(canonical) => (FontFamilyPreference::Family(canonical.clone()), canonical),
                None => (FontFamilyPreference::SystemDefault, primary),
            }
        }
    };
    TypographySnapshot::new(resolved_preference, family_name, generation)
        .ok_or_else(|| "resolved typography snapshot is invalid".to_owned())
}
