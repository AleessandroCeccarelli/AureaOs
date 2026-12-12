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
