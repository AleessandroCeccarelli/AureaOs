// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! System-wide presentation and accessibility policy.

use super::*;

impl<'a> RenderScene<'a> {
    /// Adds the active first-party interface locale to this immutable frame.
    pub fn with_locale_tag(mut self, language_tag: &str) -> Self {
        self.locale = Locale::from_language_tag(language_tag);
        self
    }

    /// Returns the active locale captured for this render frame.
    pub fn locale(&self) -> Locale {
        self.locale
    }

    /// Adds the immutable power-confirmation content captured for this frame.
    pub fn with_power_confirmation(
        mut self,
        presentation: Option<PowerConfirmationPresentation>,
    ) -> Self {
        self.power_confirmation = presentation;
        self
    }

    /// Returns the power request presentation captured for this frame.
    pub fn power_confirmation(&self) -> Option<PowerConfirmationPresentation> {
        self.power_confirmation
    }

    /// Attaches the active guided keyboard-identification prompt.
    pub fn with_keyboard_identification(
        mut self,
        presentation: Option<
            aurea_desktop_api::input::keyboard::KeyboardIdentificationPresentation,
        >,
    ) -> Self {
        self.keyboard_identification = presentation;
        self
    }

    /// Returns the guided keyboard-identification prompt for this frame.
    pub fn keyboard_identification(
        &self,
    ) -> Option<&aurea_desktop_api::input::keyboard::KeyboardIdentificationPresentation> {
        self.keyboard_identification.as_ref()
    }

    /// Captures the shared desktop reduced-motion preference for overlay rendering.
    pub fn with_reduced_motion(mut self, reduced: bool) -> Self {
        self.reduced_motion = reduced;
        self
    }

    /// Returns the reduced-motion policy captured for this frame.
    pub fn reduced_motion(&self) -> bool {
        self.reduced_motion
    }

    /// Captures the system opaque-material policy for floating shell surfaces.
    pub fn with_reduced_transparency(mut self, reduced: bool) -> Self {
        self.reduced_transparency = reduced;
        self
    }

    /// Returns the reduced-transparency policy captured for this frame.
    pub fn reduced_transparency(&self) -> bool {
        self.reduced_transparency
    }
}
