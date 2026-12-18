// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Notification Service
// Copyright (C) 2026 Alessandro Ceccarelli

//! Who is publishing. Assigned by the trusted layer, never by the producer.

use aurea_desktop_api::notifications::NotificationCategory;

/// Application id of the system itself.
pub const SYSTEM_APP_ID: &str = "org.aureaos.System";

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct NotificationSource {
    app_id: String,
    category: NotificationCategory,
    system: bool,
}

impl NotificationSource {
    /// An application producer; `None` for an empty application id.
    pub fn application(app_id: impl Into<String>, category: NotificationCategory) -> Option<Self> {
        let app_id = app_id.into();
        if app_id.trim().is_empty() || app_id == SYSTEM_APP_ID {
            return None;
        }
        Some(Self {
            app_id,
            category,
            system: false,
        })
    }

    /// The trusted system principal.
    pub fn system() -> Self {
        Self {
            app_id: SYSTEM_APP_ID.to_owned(),
            category: NotificationCategory::System,
            system: true,
        }
    }

    pub fn app_id(&self) -> &str {
        &self.app_id
    }

    pub const fn category(&self) -> NotificationCategory {
        self.category
    }

    pub const fn is_system(&self) -> bool {
        self.system
    }
}

#[cfg(test)]
#[path = "../tests/unit/source_tests.rs"]
mod tests;
