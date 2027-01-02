// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Shield persisted preference snapshot
// Copyright (C) 2027 Alessandro Ceccarelli

//! Read-only publication of the persisted Shield preference, separate from health.

use super::protection::ShieldProtectionSettings;

/// One consistent persisted-preference revision.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ShieldProtectionPreferencesSnapshot {
    /// Monotonic revision within this publication source.
    pub revision: u64,
    /// Last confirmed durable user preference.
    pub settings: ShieldProtectionSettings,
}

/// Read-only consumer handle backed by the Shell-owned publisher.
#[derive(Clone, Debug)]
pub struct ShieldProtectionPreferencesController {
    snapshot: std::sync::Arc<std::sync::RwLock<ShieldProtectionPreferencesSnapshot>>,
}

impl ShieldProtectionPreferencesController {
    /// Creates a source from the preference loaded from durable storage.
    pub fn new(settings: ShieldProtectionSettings) -> Self {
        Self {
            snapshot: std::sync::Arc::new(std::sync::RwLock::new(
                ShieldProtectionPreferencesSnapshot { revision: 0, settings },
            )),
        }
    }

    /// Publishes a durable preference after its transition has succeeded.
    ///
    /// Identical values are deduplicated. Revision exhaustion leaves the
    /// previous snapshot intact rather than wrapping.
    pub fn publish(&self, settings: ShieldProtectionSettings) -> bool {
        let mut current = self.snapshot.write()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if current.settings == settings {
            return false;
        }
        let Some(revision) = current.revision.checked_add(1) else {
            return false;
        };
        current.revision = revision;
        current.settings = settings;
        true
    }

    /// Reads one consistent durable-preference revision.
    pub fn snapshot(&self) -> ShieldProtectionPreferencesSnapshot {
        *self.snapshot.read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}
