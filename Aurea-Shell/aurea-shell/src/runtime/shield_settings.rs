// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Shell Shield Settings runtime adapter
// Copyright (C) 2027 Alessandro Ceccarelli

//! Narrow Shell entrypoints for the Shield Settings presentation layer.

use super::ShellRuntime;
use aurea_desktop_api::security::ShieldProtectionProfile;
use crate::desktop::settings::shield_protection::ShieldProtectionPagePresentation;

impl ShellRuntime {
    /// Attaches the shared compositor-facing Shield page projection.
    pub(crate) fn attach_shield_settings_page(
        &mut self,
        controller: aurea_desktop_api::desktop_interaction::ShieldSettingsPageController,
    ) {
        self.shield_settings_page = Some(controller);
        self.publish_shield_settings_page();
    }

    /// Applies queued UI intent on the Shell owner thread and publishes one snapshot.
    ///
    /// The first publication after dispatch exposes Applying while the session
    /// waits asynchronously. A later lifecycle poll publishes the authoritative
    /// Idle state and confirmed preferences, or a bounded error. The accepted
    /// queue result is never treated as proof that the preference was applied.
    pub(crate) fn sync_shield_settings_page(&mut self) {
        let requests = self
            .shield_settings_page
            .as_ref()
            .map(|controller| controller.take_requests())
            .unwrap_or_default();
        for request in requests {
            match request {
                aurea_desktop_api::desktop_interaction::ShieldSettingsPageRequest::SetEnabled(enabled) => {
                    let _ = self.request_shield_enabled(enabled);
                }
                aurea_desktop_api::desktop_interaction::ShieldSettingsPageRequest::SetProfile(profile) => {
                    let _ = self.request_shield_profile(profile);
                }
            }
        }
        self.publish_shield_settings_page();
    }

    fn publish_shield_settings_page(&self) {
        let Some(controller) = self.shield_settings_page.as_ref() else {
            return;
        };
        let Some(page) = self.shield_page_session.as_ref() else {
            controller.publish(aurea_desktop_api::desktop_interaction::ShieldSettingsPageSnapshot {
                last_error: Some(aurea_desktop_api::desktop_interaction::ShieldSettingsPageError::Unavailable),
                ..Default::default()
            });
            return;
        };
        let model = page.page();
        let operation = match model.operation() {
            crate::desktop::settings::shield_protection::ShieldSettingsPageOperation::Idle => {
                aurea_desktop_api::desktop_interaction::ShieldSettingsPageOperation::Idle
            }
            crate::desktop::settings::shield_protection::ShieldSettingsPageOperation::Applying => {
                aurea_desktop_api::desktop_interaction::ShieldSettingsPageOperation::Applying
            }
        };
        let last_error = match model.last_error() {
            Some(crate::desktop::settings::shield_protection::ShieldSettingsPageError::Unavailable) => {
                Some(aurea_desktop_api::desktop_interaction::ShieldSettingsPageError::Unavailable)
            }
            Some(crate::desktop::settings::shield_protection::ShieldSettingsPageError::TransitionFailed) => {
                Some(aurea_desktop_api::desktop_interaction::ShieldSettingsPageError::TransitionFailed)
            }
            None => None,
        };
        controller.publish(aurea_desktop_api::desktop_interaction::ShieldSettingsPageSnapshot {
            available: true,
            preferences: model.preferences(),
            effective: model.effective().state,
            operation,
            last_error,
            last_change_applied: model.last_change_applied(),
            revision: 0,
        });
    }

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
