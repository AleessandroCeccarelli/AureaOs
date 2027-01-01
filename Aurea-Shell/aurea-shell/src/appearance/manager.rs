// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2027 Alessandro Ceccarelli

//! Coordinates the independent theme and typography preference domains.

use std::sync::Arc;

use aurea_desktop_api::appearance::{
    AppearanceController, ThemePreference,
    typography::{FontFamilyPreference, TypographyProvider, TypographySnapshot},
};
use aurea_text_services::FontServices;

use super::{theme::ThemeManager, typography::TypographyManager};

/// Session-level coordinator. Domain rules and persistence live in child managers.
pub struct AppearanceManager {
    theme: ThemeManager,
    typography: TypographyManager,
}

impl AppearanceManager {
    pub fn start(fonts: FontServices) -> Result<Self, String> {
        Ok(Self {
            theme: ThemeManager::start()?,
            typography: TypographyManager::start(fonts)?,
        })
    }

    pub fn typography_provider(&self) -> Arc<dyn TypographyProvider> {
        self.typography.provider()
    }

    pub fn initialize_appearance(&self, appearance: &AppearanceController) {
        self.theme.initialize(appearance);
    }

    pub fn set_theme_preference(
        &self,
        appearance: &AppearanceController,
        preference: ThemePreference,
    ) -> Result<bool, String> {
        self.theme.set(appearance, preference)
    }

    pub fn theme_preference(&self) -> ThemePreference {
        self.theme.preference()
    }

    pub fn set_font_family_preference(
        &self,
        preference: FontFamilyPreference,
    ) -> Result<bool, String> {
        self.typography.set_preference(preference)
    }

    pub fn typography_snapshot(&self) -> TypographySnapshot {
        self.typography.snapshot()
    }
}
