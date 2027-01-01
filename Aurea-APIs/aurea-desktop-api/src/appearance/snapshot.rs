// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2027 Alessandro Ceccarelli

//! Resolved appearance state and accessibility projection.

use super::{ColorScheme, FormProfile, PaletteId, ThemePreference};

/// Appearance state delivered consistently to compatible applications.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AppearanceSnapshot {
    pub preference: ThemePreference,
    pub color_scheme: ColorScheme,
    pub palette: PaletteId,
    pub form: FormProfile,
    pub reduced_motion: bool,
    pub reduced_transparency: bool,
    pub high_contrast: bool,
}

impl AppearanceSnapshot {
    /// Projects the canonical session accessibility preferences onto the
    /// visual accessibility fields consumed by appearance-aware clients.
    ///
    /// Accessibility remains the source of truth for these overlapping
    /// preferences. Theme, palette and form identity are left unchanged.
    pub fn apply_accessibility(
        mut self,
        accessibility: &crate::accessibility::AccessibilitySnapshot,
    ) -> Self {
        self.reduced_motion = accessibility.reduce_motion;
        self.reduced_transparency = accessibility.reduce_transparency;
        self.high_contrast = accessibility.high_contrast;
        self
    }
}

impl Default for AppearanceSnapshot {
    fn default() -> Self {
        Self {
            preference: ThemePreference::System,
            color_scheme: ColorScheme::Light,
            palette: PaletteId::Aurea,
            form: FormProfile::Aurea,
            reduced_motion: false,
            reduced_transparency: false,
            high_contrast: false,
        }
    }
}
