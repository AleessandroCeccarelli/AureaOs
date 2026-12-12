// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shield lifecycle controller
// Copyright (C) 2026 Alessandro Ceccarelli

//! Applies persisted Shield preferences through the trusted runtime boundary.
//!
//! The controller owns preference-to-runtime sequencing and the effective
//! status. Concrete service managers implement `ShieldRuntime`; this module
//! does not start systemd units, access ClamD directly or alter Linux baseline
//! security controls.

use aurea_desktop_api::security::{
    ShieldProtectionDegradation, ShieldProtectionSettings, ShieldProtectionState,
};

use super::{ShieldSettingsStore, ShieldSettingsStoreError};

/// Narrow lifecycle boundary implemented by the platform service integration.
///
/// Implementations must be idempotent. Activation must verify the components
/// required by the selected profile before returning success. Deactivation
/// must stop admission of optional work, cancel or drain outstanding work and
/// release optional resources before returning success.
///
/// Calls may block while services transition. Invoke the controller from a
/// dedicated service worker, never from a compositor or UI event loop.
pub trait ShieldRuntime: Send + Sync {
    fn activate(
        &self,
        settings: ShieldProtectionSettings,
    ) -> Result<(), ShieldProtectionDegradation>;

    fn deactivate(&self) -> Result<(), ShieldProtectionDegradation>;
}

/// Coordinates durable user intent with the observed Shield runtime posture.
pub struct ShieldProtectionController {
    settings: ShieldSettingsStore,
    runtime: Box<dyn ShieldRuntime>,
    state: ShieldProtectionState,
}

impl ShieldProtectionController {
    /// Creates a controller without claiming that the runtime is already ready.
    pub fn new(settings: ShieldSettingsStore, runtime: Box<dyn ShieldRuntime>) -> Self {
        Self {
            settings,
            runtime,
            state: ShieldProtectionState::Starting,
        }
    }

    /// Applies the persisted preference during trusted service startup.
    pub fn initialize(&mut self) -> ShieldProtectionState {
        self.reconcile()
    }

    /// Returns the currently persisted user preference.
    pub const fn settings(&self) -> ShieldProtectionSettings {
        self.settings.settings()
    }

    /// Returns the last effective runtime state, never inferred from settings.
    pub const fn state(&self) -> ShieldProtectionState {
        self.state
    }

    /// Persists the requested preference before attempting the runtime change.
    ///
    /// If persistence fails, no runtime transition is attempted. If activation
    /// or shutdown is incomplete, the preference remains saved and the returned
    /// state reports the actual degraded posture for the service/UI to explain.
    pub fn set_settings(
        &mut self,
        settings: ShieldProtectionSettings,
    ) -> Result<ShieldProtectionState, ShieldSettingsStoreError> {
        self.settings.set(settings)?;
        Ok(self.reconcile())
    }

    /// Re-applies the current preference after a dependency or health change.
    pub fn reconcile(&mut self) -> ShieldProtectionState {
        if self.settings.settings().is_enabled() {
            self.state = ShieldProtectionState::Starting;
            self.state = match self.runtime.activate(self.settings.settings()) {
                Ok(()) => ShieldProtectionState::Active,
                Err(reason) => ShieldProtectionState::Degraded(reason),
            };
        } else {
            self.state = ShieldProtectionState::Stopping;
            self.state = match self.runtime.deactivate() {
                Ok(()) => ShieldProtectionState::Disabled,
                Err(_) => ShieldProtectionState::Degraded(
                    ShieldProtectionDegradation::ShutdownIncomplete,
                ),
            };
        }

        self.state
    }
}
