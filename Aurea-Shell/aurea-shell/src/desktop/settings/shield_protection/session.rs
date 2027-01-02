// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Shield Settings session coordinator
// Copyright (C) 2027 Alessandro Ceccarelli

//! Bridges the Shield page model to Shell-owned asynchronous capabilities.

use std::sync::mpsc::{Receiver, TryRecvError};

use aurea_desktop_api::security::{
    ShieldProtectionPreferencesController, ShieldProtectionProfile,
    ShieldProtectionStatusController, ShieldSettingsCommandError,
    ShieldSettingsController,
};

use super::manager::{
    ShieldProtectionPageManager, ShieldSettingsPageError,
};

/// Owns one live Shield Settings page interaction session.
pub struct ShieldProtectionPageSession {
    page: ShieldProtectionPageManager,
    settings: ShieldSettingsController,
    preferences: ShieldProtectionPreferencesController,
    status: ShieldProtectionStatusController,
    pending: Option<Receiver<Result<(), ShieldSettingsCommandError>>>,
}

impl ShieldProtectionPageSession {
    /// Creates a page session from the authoritative Shell publication sources.
    pub fn new(
        settings: ShieldSettingsController,
        preferences: ShieldProtectionPreferencesController,
        status: ShieldProtectionStatusController,
    ) -> Self {
        let page = ShieldProtectionPageManager::new(
            preferences.snapshot(),
            status.snapshot(),
        );
        Self {
            page,
            settings,
            preferences,
            status,
            pending: None,
        }
    }

    /// Returns the current page model.
    pub const fn page(&self) -> &ShieldProtectionPageManager {
        &self.page
    }

    /// Refreshes external snapshots and collects a completed asynchronous update.
    ///
    /// This method never waits for the service worker or performs blocking I/O.
    pub fn poll(&mut self) {
        if let Some(pending) = self.pending.as_ref() {
            match pending.try_recv() {
                Ok(result) => {
                    self.pending = None;
                    self.page.complete_update(result);
                }
                Err(TryRecvError::Disconnected) => {
                    self.pending = None;
                    self.page.complete_update(Err(ShieldSettingsCommandError::Unavailable));
                }
                Err(TryRecvError::Empty) => {}
            }
        }

        self.page.refresh_preferences(self.preferences.snapshot());
        self.page.refresh_effective(self.status.snapshot());
    }

    /// Requests an enabled-state change without blocking the presentation thread.
    pub fn request_enabled(&mut self, enabled: bool) -> bool {
        let Some(next) = self.page.begin_enabled_update(enabled) else {
            return false;
        };
        self.dispatch(next)
    }

    /// Requests a protection-profile change without blocking the presentation thread.
    pub fn request_profile(&mut self, profile: ShieldProtectionProfile) -> bool {
        let Some(next) = self.page.begin_profile_update(profile) else {
            return false;
        };
        self.dispatch(next)
    }

    fn dispatch(
        &mut self,
        next: aurea_desktop_api::security::ShieldProtectionSettings,
    ) -> bool {
        match self.settings.request_update(next) {
            Ok(receiver) => {
                self.pending = Some(receiver);
                true
            }
            Err(error) => {
                self.page.complete_update(Err(error));
                false
            }
        }
    }
}

impl From<ShieldSettingsPageError> for bool {
    fn from(error: ShieldSettingsPageError) -> Self {
        matches!(error, ShieldSettingsPageError::Unavailable)
    }
}
