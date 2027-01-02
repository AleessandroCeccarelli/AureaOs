// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Shield Settings presentation model
// Copyright (C) 2027 Alessandro Ceccarelli

//! Localized, immutable view data for the Shield Settings page.

use aurea_desktop_api::security::{
    ShieldProtectionDegradation, ShieldProtectionProfile, ShieldProtectionState,
};
use aurea_human_interfaces::localization::{Locale, ShieldDegradationText, ShieldProtectionText};

use super::manager::{
    ShieldProtectionPageManager, ShieldSettingsPageError, ShieldSettingsPageOperation,
};

/// Stable identity of a Shield request lifecycle announcement.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ShieldProtectionAnnouncementKind {
    Applying,
    Unavailable,
    TransitionFailed,
    ChangeApplied,
}

/// Complete localized view data consumed by the Settings renderer.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ShieldProtectionPagePresentation {
    pub title: &'static str,
    pub description: &'static str,
    pub protection_title: &'static str,
    pub protection_description: &'static str,
    pub enabled_label: &'static str,
    pub disabled_label: &'static str,
    pub profile_title: &'static str,
    pub profile_description: &'static str,
    pub profile_label: &'static str,
    /// Stable localized choices for the profile selector.
    pub essential_profile_label: &'static str,
    pub balanced_profile_label: &'static str,
    pub advanced_profile_label: &'static str,
    pub status_title: &'static str,
    pub status_label: &'static str,
    /// Localized progress text shown while a preference is being applied.
    pub applying_label: &'static str,
    /// Polite live-region text for the latest request lifecycle transition.
    pub announcement_message: Option<&'static str>,
    /// Event identity; renderers announce only when this revision changes.
    pub announcement_revision: u64,
    /// Typed lifecycle identity, independent of localized wording.
    pub announcement_kind: Option<ShieldProtectionAnnouncementKind>,
    pub error_message: Option<&'static str>,
    /// Cause-specific explanation when effective protection is degraded.
    pub degradation_message: Option<&'static str>,
    /// Stable profile identity for controls; the label is display-only.
    pub profile: ShieldProtectionProfile,
    /// Effective runtime state, including the precise degradation cause.
    pub effective_state: ShieldProtectionState,
    pub enabled: bool,
    pub applying: bool,
    pub effectively_active: bool,
}

impl ShieldProtectionPagePresentation {
    /// Projects the authoritative page model into localized display data.
    ///
    /// Saved preference and effective service state remain distinct fields;
    /// a requested enabled state is never presented as confirmed protection.
    pub fn from_page(page: &ShieldProtectionPageManager, locale: Locale) -> Self {
        let preferences = page.preferences();
        let effective = page.effective();
        let status_label = match effective.state {
            ShieldProtectionState::Disabled => ShieldProtectionText::StatusDisabled,
            ShieldProtectionState::Starting => ShieldProtectionText::StatusStarting,
            ShieldProtectionState::Active => ShieldProtectionText::StatusActive,
            ShieldProtectionState::Degraded(_) => ShieldProtectionText::StatusDegraded,
            ShieldProtectionState::Stopping => ShieldProtectionText::StatusStopping,
        };
        let profile_label = match preferences.profile() {
            ShieldProtectionProfile::Essential => ShieldProtectionText::Essential,
            ShieldProtectionProfile::Balanced => ShieldProtectionText::Balanced,
            ShieldProtectionProfile::Advanced => ShieldProtectionText::Advanced,
        };
        let degradation_message = match effective.state {
            ShieldProtectionState::Degraded(reason) => {
                let text = match reason {
                    ShieldProtectionDegradation::ScannerUnavailable => ShieldDegradationText::ScannerUnavailable,
                    ShieldProtectionDegradation::ThreatDatabaseUnavailable => ShieldDegradationText::ThreatDatabaseUnavailable,
                    ShieldProtectionDegradation::ThreatDatabaseStale => ShieldDegradationText::ThreatDatabaseStale,
                    ShieldProtectionDegradation::AuditSourceUnavailable => ShieldDegradationText::AuditSourceUnavailable,
                    ShieldProtectionDegradation::AuditEventLoss => ShieldDegradationText::AuditEventLoss,
                    ShieldProtectionDegradation::PolicyUnavailable => ShieldDegradationText::PolicyUnavailable,
                    ShieldProtectionDegradation::ResourcePressure => ShieldDegradationText::ResourcePressure,
                    ShieldProtectionDegradation::ShutdownIncomplete => ShieldDegradationText::ShutdownIncomplete,
                };
                Some(text.resolve(locale))
            }
            _ => None,
        };
        let announcement_kind = if page.operation() == ShieldSettingsPageOperation::Applying {
            Some(ShieldProtectionAnnouncementKind::Applying)
        } else if let Some(error) = page.last_error() {
            Some(match error {
                ShieldSettingsPageError::Unavailable => ShieldProtectionAnnouncementKind::Unavailable,
                ShieldSettingsPageError::TransitionFailed => ShieldProtectionAnnouncementKind::TransitionFailed,
            })
        } else if page.last_change_applied() {
            Some(ShieldProtectionAnnouncementKind::ChangeApplied)
        } else {
            None
        };
        let announcement_message = match announcement_kind {
            Some(ShieldProtectionAnnouncementKind::Applying) => {
                Some(ShieldProtectionText::Applying.resolve(locale))
            }
            Some(ShieldProtectionAnnouncementKind::Unavailable) => {
                Some(ShieldProtectionText::Unavailable.resolve(locale))
            }
            Some(ShieldProtectionAnnouncementKind::TransitionFailed) => {
                Some(ShieldProtectionText::TransitionFailed.resolve(locale))
            }
            Some(ShieldProtectionAnnouncementKind::ChangeApplied) => {
                Some(ShieldProtectionText::ChangeApplied.resolve(locale))
            }
            None => None,
        };
        let error_message = match page.last_error() {
            Some(ShieldSettingsPageError::Unavailable) => {
                Some(ShieldProtectionText::Unavailable.resolve(locale))
            }
            Some(ShieldSettingsPageError::TransitionFailed) => {
                Some(ShieldProtectionText::TransitionFailed.resolve(locale))
            }
            None => None,
        };

        Self {
            title: ShieldProtectionText::SectionTitle.resolve(locale),
            description: ShieldProtectionText::Description.resolve(locale),
            protection_title: ShieldProtectionText::ProtectionTitle.resolve(locale),
            protection_description: ShieldProtectionText::ProtectionDescription.resolve(locale),
            enabled_label: ShieldProtectionText::Enabled.resolve(locale),
            disabled_label: ShieldProtectionText::Disabled.resolve(locale),
            profile_title: ShieldProtectionText::ProfileTitle.resolve(locale),
            profile_description: ShieldProtectionText::ProfileDescription.resolve(locale),
            profile_label: profile_label.resolve(locale),
            essential_profile_label: ShieldProtectionText::Essential.resolve(locale),
            balanced_profile_label: ShieldProtectionText::Balanced.resolve(locale),
            advanced_profile_label: ShieldProtectionText::Advanced.resolve(locale),
            status_title: ShieldProtectionText::StatusTitle.resolve(locale),
            status_label: status_label.resolve(locale),
            applying_label: ShieldProtectionText::Applying.resolve(locale),
            announcement_message,
            announcement_revision: page.announcement_revision(),
            announcement_kind,
            error_message,
            degradation_message,
            profile: preferences.profile(),
            effective_state: effective.state,
            enabled: preferences.is_enabled(),
            applying: page.operation() == ShieldSettingsPageOperation::Applying,
            effectively_active: page.is_effectively_active(),
        }
    }
}
