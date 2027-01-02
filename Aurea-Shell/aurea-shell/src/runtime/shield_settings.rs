// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Shell Shield Settings runtime adapter
// Copyright (C) 2027 Alessandro Ceccarelli

//! Narrow Shell entrypoints for the Shield Settings presentation layer.

use super::ShellRuntime;
use aurea_desktop_api::security::ShieldProtectionProfile;
use crate::desktop::settings::shield_protection::ShieldProtectionPagePresentation;

impl ShellRuntime {
    /// Returns the latest localized Shield page view, when the service is attached.
    pub(crate) fn shield_settings_presentation(
        &self,
    ) -> Option<ShieldProtectionPagePresentation> {
        self.shield_page_session
            .as_ref()
            .map(|page| page.presentation(self.desktop.settings.locale()))
    }

    /// Routes a user-requested enabled preference through the page coordinator.
    pub(crate) fn request_shield_enabled(&mut self, enabled: bool) -> bool {
        self.shield_page_session
            .as_mut()
            .is_some_and(|page| page.request_enabled(enabled))
    }

    /// Routes a user-requested profile through the page coordinator.
    pub(crate) fn request_shield_profile(
        &mut self,
        profile: ShieldProtectionProfile,
    ) -> bool {
        self.shield_page_session
            .as_mut()
            .is_some_and(|page| page.request_profile(profile))
    }
}
