// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shield runtime protection state
// Copyright (C) 2026 Alessandro Ceccarelli

//! Observable runtime state, deliberately separate from saved user settings.

/// Why the additional Shield layer cannot currently provide its full posture.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum ShieldProtectionDegradation {
    ScannerUnavailable,
    ThreatDatabaseUnavailable,
    ThreatDatabaseStale,
    AuditSourceUnavailable,
    AuditEventLoss,
    PolicyUnavailable,
    ResourcePressure,
    /// The service could not complete an orderly shutdown of optional Shield work.
    ShutdownIncomplete,
}

/// Effective state reported by the trusted Shield service to Settings.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum ShieldProtectionState {
    /// The user disabled the optional Aurea Shield layer.
    Disabled,
    /// The service is applying the requested profile or starting dependencies.
    Starting,
    /// Required components for the selected profile are healthy.
    Active,
    /// The requested protection posture is not fully available or verified.
    Degraded(ShieldProtectionDegradation),
    /// The service is stopping optional work before becoming disabled.
    Stopping,
}


/// Immutable effective-state snapshot exposed to trusted Shell consumers.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ShieldProtectionSnapshot {
    /// Monotonic revision within this controller's lifetime.
    pub revision: u64,
    /// Confirmed effective posture; never inferred from saved preferences.
    pub state: ShieldProtectionState,
}

/// Thread-safe publication boundary for the effective Shield protection state.
#[derive(Clone, Debug)]
pub struct ShieldProtectionStatusController {
    snapshot: std::sync::Arc<std::sync::RwLock<ShieldProtectionSnapshot>>,
}

impl Default for ShieldProtectionStatusController {
    fn default() -> Self {
        Self::new()
    }
}

impl ShieldProtectionStatusController {
    /// Creates a status source in Starting state, revision zero.
    pub fn new() -> Self {
        Self {
            snapshot: std::sync::Arc::new(std::sync::RwLock::new(
                ShieldProtectionSnapshot {
                    revision: 0,
                    state: ShieldProtectionState::Starting,
                },
            )),
        }
    }

    /// Publishes an observed effective state. Unchanged states are deduplicated.
    ///
    /// Returns true only when the visible state changes. Revision exhaustion
    /// leaves the last published state intact rather than wrapping and making
    /// stale consumers mistake a new state for an old revision.
    pub fn publish(&self, state: ShieldProtectionState) -> bool {
        let mut current = self
            .snapshot
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if current.state == state {
            return false;
        }
        let Some(revision) = current.revision.checked_add(1) else {
            return false;
        };
        current.revision = revision;
        current.state = state;
        true
    }

    /// Returns one consistent state/revision pair.
    pub fn snapshot(&self) -> ShieldProtectionSnapshot {
        *self
            .snapshot
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}
