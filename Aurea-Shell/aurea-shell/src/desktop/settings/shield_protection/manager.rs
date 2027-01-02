// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Shield Settings page model
// Copyright (C) 2027 Alessandro Ceccarelli

//! Presentation-independent state for the Shield page inside System Settings.
//!
//! This manager never performs service operations. It stages one user intent,
//! accepts the authoritative asynchronous command result, and keeps saved
//! preferences separate from the effective protection snapshot.

use aurea_desktop_api::security::{
    ShieldProtectionProfile, ShieldProtectionSettings, ShieldProtectionSnapshot,
    ShieldProtectionState, ShieldSettingsCommandError,
};

/// User-visible state of a Shield preference transition.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ShieldSettingsPageOperation {
    Idle,
    Applying,
}

/// Bounded failure classification for the Settings page.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ShieldSettingsPageError {
    Unavailable,
    TransitionFailed,
}

/// State coordinator for the Shield protection page.
#[derive(Clone, Debug)]
pub struct ShieldProtectionPageManager {
    preferences: ShieldProtectionSettings,
    effective: ShieldProtectionSnapshot,
    operation: ShieldSettingsPageOperation,
    last_error: Option<ShieldSettingsPageError>,
}

impl ShieldProtectionPageManager {
    /// Creates a page model from authoritative persisted and effective state.
    pub const fn new(
        preferences: ShieldProtectionSettings,
        effective: ShieldProtectionSnapshot,
    ) -> Self {
        Self {
            preferences,
            effective,
            operation: ShieldSettingsPageOperation::Idle,
            last_error: None,
        }
    }

    /// Returns the last confirmed persisted preferences.
    pub const fn preferences(&self) -> ShieldProtectionSettings {
        self.preferences
    }

    /// Returns the latest confirmed effective runtime state.
    pub const fn effective(&self) -> ShieldProtectionSnapshot {
        self.effective
    }

    /// Returns whether a preference transition is awaiting its result.
    pub const fn operation(&self) -> ShieldSettingsPageOperation {
        self.operation
    }

    /// Returns the most recent bounded transition error, if any.
    pub const fn last_error(&self) -> Option<ShieldSettingsPageError> {
        self.last_error
    }

    /// Stages a preference update; callers dispatch it through the Shell capability.
    ///
    /// The page remains bound to the last persisted value until the service
    /// supervisor confirms success. A second update is rejected while one is
    /// already in flight.
    pub fn begin_update(
        &mut self,
        next: ShieldProtectionSettings,
    ) -> Option<ShieldProtectionSettings> {
        if self.operation == ShieldSettingsPageOperation::Applying
            || self.preferences == next
        {
            return None;
        }
        self.operation = ShieldSettingsPageOperation::Applying;
        self.last_error = None;
        Some(next)
    }

    /// Applies the authoritative result returned by the asynchronous command.
    pub fn complete_update(
        &mut self,
        result: Result<(), ShieldSettingsCommandError>,
    ) {
        if self.operation != ShieldSettingsPageOperation::Applying {
            return;
        }
        self.operation = ShieldSettingsPageOperation::Idle;
        self.last_error = match result {
            Ok(()) => None,
            Err(ShieldSettingsCommandError::Unavailable) => {
                Some(ShieldSettingsPageError::Unavailable)
            }
            Err(ShieldSettingsCommandError::TransitionFailed) => {
                Some(ShieldSettingsPageError::TransitionFailed)
            }
        };
    }

    /// Reconciles the displayed preference after a confirmed successful update.
    ///
    /// The caller supplies the new persisted value only after command success;
    /// failed transitions must leave the previous preference visible.
    pub fn confirm_preferences(&mut self, preferences: ShieldProtectionSettings) {
        if self.operation == ShieldSettingsPageOperation::Idle && self.last_error.is_none() {
            self.preferences = preferences;
        }
    }

    /// Refreshes the effective runtime snapshot without changing saved preferences.
    pub fn refresh_effective(&mut self, effective: ShieldProtectionSnapshot) {
        if effective.revision >= self.effective.revision {
            self.effective = effective;
        }
    }

    /// Stages an enabled/disabled preference while retaining the selected profile.
    pub fn begin_enabled_update(&mut self, enabled: bool) -> Option<ShieldProtectionSettings> {
        self.begin_update(self.preferences.with_enabled(enabled))
    }

    /// Stages a profile change while retaining the enabled preference.
    pub fn begin_profile_update(
        &mut self,
        profile: ShieldProtectionProfile,
    ) -> Option<ShieldProtectionSettings> {
        self.begin_update(self.preferences.with_profile(profile))
    }

    /// Whether the effective state confirms that additional Shield protection is active.
    pub const fn is_effectively_active(&self) -> bool {
        matches!(self.effective.state, ShieldProtectionState::Active)
    }
}
