// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

//! Active locale and locale preference projections.

/// Shared active interface locale sampled by compositor render frames.
#[derive(Debug, Clone)]
pub struct ActiveLocaleController {
    language_tag: std::sync::Arc<std::sync::RwLock<String>>,
}

impl Default for ActiveLocaleController {
    fn default() -> Self {
        Self::new("en-US")
    }
}

impl ActiveLocaleController {
    /// Creates a locale projection with the supplied initial language.
    pub fn new(language_tag: impl Into<String>) -> Self {
        Self {
            language_tag: std::sync::Arc::new(std::sync::RwLock::new(language_tag.into())),
        }
    }

    /// Publishes the active locale after Shell has accepted and persisted it.
    pub fn set(&self, language_tag: impl Into<String>) {
        *self
            .language_tag
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = language_tag.into();
    }

    /// Returns an owned locale snapshot without exposing the lock.
    pub fn snapshot(&self) -> String {
        self.language_tag
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }
}

/// Observable state of the most recent interface-language request.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum LocalePreferenceStatus {
    #[default]
    Idle,
    Pending {
        language_tag: String,
    },
    Saved {
        language_tag: String,
    },
    Failed {
        language_tag: String,
        reason: String,
    },
}

/// Shared status channel for the future Settings language picker.
#[derive(Debug, Clone, Default)]
pub struct LocalePreferenceController {
    status: std::sync::Arc<std::sync::RwLock<LocalePreferenceStatus>>,
}

impl LocalePreferenceController {
    /// Marks a locale request as queued for Shell processing.
    pub fn mark_pending(&self, language_tag: String) {
        *self
            .status
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner) =
            LocalePreferenceStatus::Pending { language_tag };
    }

    /// Publishes the final persistence result for a locale request.
    pub fn complete(&self, language_tag: String, result: Result<(), String>) {
        let status = match result {
            Ok(()) => LocalePreferenceStatus::Saved { language_tag },
            Err(reason) => LocalePreferenceStatus::Failed {
                language_tag,
                reason,
            },
        };
        *self
            .status
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = status;
    }

    /// Returns an owned snapshot of the latest locale request status.
    pub fn snapshot(&self) -> LocalePreferenceStatus {
        self.status
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }
}
