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
    ShieldProtectionPreferencesSnapshot, ShieldProtectionProfile, ShieldProtectionSettings,
    ShieldProtectionSnapshot, ShieldProtectionState, ShieldSettingsCommandError,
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
    preference_revision: u64,
    effective: ShieldProtectionSnapshot,
    operation: ShieldSettingsPageOperation,
    pending_preferences: Option<ShieldProtectionSettings>,
    last_error: Option<ShieldSettingsPageError>,
    last_change_applied: bool,
    announcement_revision: u64,
}

impl ShieldProtectionPageManager {
    /// Creates a page model from authoritative persisted and effective state.
    pub const fn new(
        preferences: ShieldProtectionPreferencesSnapshot,
        effective: ShieldProtectionSnapshot,
    ) -> Self {
        Self {
            preferences: preferences.settings,
            preference_revision: preferences.revision,
            effective,
            operation: ShieldSettingsPageOperation::Idle,
            pending_preferences: None,
            last_error: None,
            last_change_applied: false,
            announcement_revision: 0,
        }
    }

    /// Returns the last confirmed persisted preferences.
    pub const fn preferences(&self) -> ShieldProtectionSettings {
        self.preferences
    }

    /// Returns the revision of the last confirmed persisted preference.
    pub const fn preference_revision(&self) -> u64 {
        self.preference_revision
    }

    /// Reconciles persisted preferences without accepting stale publications.
    pub fn refresh_preferences(&mut self, snapshot: ShieldProtectionPreferencesSnapshot) {
        if snapshot.revision > self.preference_revision
            && self.operation == ShieldSettingsPageOperation::Idle
        {
            self.preferences = snapshot.settings;
            self.preference_revision = snapshot.revision;
            self.last_error = None;
        }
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

    /// Whether the most recently completed page request was confirmed successfully.
    pub const fn last_change_applied(&self) -> bool {
        self.last_change_applied
    }

    /// Monotonic identity for the latest user-visible request lifecycle event.
    ///
    /// Renderers use this value to announce a new event exactly once, even when
    /// two consecutive requests produce the same localized message.
    pub const fn announcement_revision(&self) -> u64 {
        self.announcement_revision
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
        self.pending_preferences = Some(next);
        self.last_error = None;
        self.last_change_applied = false;
        self.announcement_revision = self.announcement_revision.saturating_add(1);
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
        self.announcement_revision = self.announcement_revision.saturating_add(1);
        self.last_error = match result {
            Ok(()) => {
                if let Some(preferences) = self.pending_preferences.take() {
                    self.preferences = preferences;
                }
                self.last_change_applied = true;
                None
            }
            Err(ShieldSettingsCommandError::Unavailable) => {
                self.pending_preferences = None;
                self.last_change_applied = false;
                Some(ShieldSettingsPageError::Unavailable)
            }
            Err(ShieldSettingsCommandError::TransitionFailed) => {
                self.pending_preferences = None;
                self.last_change_applied = false;
                Some(ShieldSettingsPageError::TransitionFailed)
            }
        };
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
