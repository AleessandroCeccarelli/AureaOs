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

use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

use aurea_desktop_api::security::{
    ShieldProtectionDegradation, ShieldProtectionSettings, ShieldProtectionState,
};

use super::{
    ShieldDependency, ShieldDependencyHealth, ShieldDependencyHealthMonitor, ShieldSettingsStore,
    ShieldSettingsStoreError,
};

/// Narrow lifecycle boundary implemented by the platform service integration.
///
/// Implementations must be idempotent. Activation must verify the components
/// required by the selected profile before returning success. Deactivation
/// must stop admission of optional work, cancel or drain outstanding work and
/// release optional resources before returning success.
///
/// Records only effective protection-state transitions in the trusted audit path.
pub trait ShieldProtectionEventRecorder: Send + Sync {
    fn record_protection_transition(
        &self,
        previous: ShieldProtectionState,
        current: ShieldProtectionState,
    ) -> std::io::Result<()>;
}

/// Narrow lifecycle boundary implemented by the platform service integration.
///
/// Implementations must be idempotent. Activation verifies the selected
/// profile's required components; deactivation stops admission of optional
/// work, drains or cancels outstanding work and releases optional resources.
/// Calls may block, so the controller belongs on a dedicated service worker,
/// never on a compositor or UI event loop.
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
    event_recorder: Option<Arc<dyn ShieldProtectionEventRecorder>>,
    audit_recording_healthy: AtomicBool,
    health: Option<Arc<ShieldDependencyHealthMonitor>>,
}

impl ShieldProtectionController {
    /// Creates a controller without claiming that the runtime is already ready.
    pub fn new(settings: ShieldSettingsStore, runtime: Box<dyn ShieldRuntime>) -> Self {
        Self {
            settings,
            runtime,
            state: ShieldProtectionState::Starting,
            event_recorder: None,
            audit_recording_healthy: AtomicBool::new(true),
            health: None,
        }
    }

    /// Creates a controller with durable lifecycle-event recording.
    pub fn new_with_event_recorder(
        settings: ShieldSettingsStore,
        runtime: Box<dyn ShieldRuntime>,
        event_recorder: Arc<dyn ShieldProtectionEventRecorder>,
    ) -> Self {
        Self {
            settings,
            runtime,
            state: ShieldProtectionState::Starting,
            event_recorder: Some(event_recorder),
            audit_recording_healthy: AtomicBool::new(true),
            health: None,
        }
    }

    /// Creates a controller with both dependency reconciliation and lifecycle auditing.
    pub fn new_with_health_monitor_and_event_recorder(
        settings: ShieldSettingsStore,
        runtime: Box<dyn ShieldRuntime>,
        health: Arc<ShieldDependencyHealthMonitor>,
        event_recorder: Arc<dyn ShieldProtectionEventRecorder>,
    ) -> Self {
        Self {
            settings,
            runtime,
            state: ShieldProtectionState::Starting,
            event_recorder: Some(event_recorder),
            audit_recording_healthy: AtomicBool::new(true),
            health: Some(health),
        }
    }

    /// Creates a controller that reconciles against trusted dependency health.
    pub fn new_with_health_monitor(
        settings: ShieldSettingsStore,
        runtime: Box<dyn ShieldRuntime>,
        health: Arc<ShieldDependencyHealthMonitor>,
    ) -> Self {
        Self {
            settings,
            runtime,
            state: ShieldProtectionState::Starting,
            event_recorder: None,
            audit_recording_healthy: AtomicBool::new(true),
            health: Some(health),
        }
    }

    /// Returns None when lifecycle recording is not configured.
    pub fn audit_recording_healthy(&self) -> Option<bool> {
        self.event_recorder
            .as_ref()
            .map(|_| self.audit_recording_healthy.load(Ordering::Acquire))
    }

    fn publish_transition(&self, previous: ShieldProtectionState, current: ShieldProtectionState) {
        if previous == current {
            return;
        }
        if let Some(recorder) = &self.event_recorder
            && recorder
                .record_protection_transition(previous, current)
                .is_err()
        {
            self.audit_recording_healthy.store(false, Ordering::Release);
        }
    }

    fn degraded_dependency_state(&self) -> Option<ShieldProtectionState> {
        let health = self.health.as_ref()?;

        // A failed transition write is itself a loss of the security audit
        // guarantee. Do not let an unchanged dependency observation hide it:
        // the monitor deliberately keeps its last journaled state after a
        // failed write so a later changed observation can retry the record.
        if !health.audit_recording_healthy() {
            return Some(ShieldProtectionState::Degraded(
                ShieldProtectionDegradation::AuditEventLoss,
            ));
        }

        match health.state(ShieldDependency::AuditPipeline) {
            None => {
                if health
                    .observe(
                        ShieldDependency::AuditPipeline,
                        ShieldDependencyHealth::Unavailable,
                    )
                    .is_err()
                {
                    return Some(ShieldProtectionState::Degraded(
                        ShieldProtectionDegradation::AuditEventLoss,
                    ));
                }
                return Some(ShieldProtectionState::Degraded(
                    ShieldProtectionDegradation::AuditSourceUnavailable,
                ));
            }
            Some(ShieldDependencyHealth::Unavailable | ShieldDependencyHealth::Stale) => {
                return Some(ShieldProtectionState::Degraded(
                    ShieldProtectionDegradation::AuditSourceUnavailable,
                ));
            }
            Some(ShieldDependencyHealth::EventLoss) => {
                return Some(ShieldProtectionState::Degraded(
                    ShieldProtectionDegradation::AuditEventLoss,
                ));
            }
            Some(ShieldDependencyHealth::Healthy) => {}
        }

        match health.state(ShieldDependency::Scanner) {
            None => {
                if health
                    .observe(
                        ShieldDependency::Scanner,
                        ShieldDependencyHealth::Unavailable,
                    )
                    .is_err()
                {
                    return Some(ShieldProtectionState::Degraded(
                        ShieldProtectionDegradation::AuditEventLoss,
                    ));
                }
                return Some(ShieldProtectionState::Degraded(
                    ShieldProtectionDegradation::ScannerUnavailable,
                ));
            }
            Some(ShieldDependencyHealth::Healthy) => {}
            Some(
                ShieldDependencyHealth::Unavailable
                | ShieldDependencyHealth::Stale
                | ShieldDependencyHealth::EventLoss,
            ) => {
                return Some(ShieldProtectionState::Degraded(
                    ShieldProtectionDegradation::ScannerUnavailable,
                ));
            }
        }

        match health.state(ShieldDependency::ThreatDatabase) {
            None => {
                if health
                    .observe(
                        ShieldDependency::ThreatDatabase,
                        ShieldDependencyHealth::Unavailable,
                    )
                    .is_err()
                {
                    return Some(ShieldProtectionState::Degraded(
                        ShieldProtectionDegradation::AuditEventLoss,
                    ));
                }
                return Some(ShieldProtectionState::Degraded(
                    ShieldProtectionDegradation::ThreatDatabaseUnavailable,
                ));
            }
            Some(ShieldDependencyHealth::Healthy) => {}
            Some(ShieldDependencyHealth::Unavailable | ShieldDependencyHealth::EventLoss) => {
                return Some(ShieldProtectionState::Degraded(
                    ShieldProtectionDegradation::ThreatDatabaseUnavailable,
                ));
            }
            Some(ShieldDependencyHealth::Stale) => {
                return Some(ShieldProtectionState::Degraded(
                    ShieldProtectionDegradation::ThreatDatabaseStale,
                ));
            }
        }

        None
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
    ///
    /// Transitional states are internal to this synchronous operation. Only
    /// the final effective state is published to the durable transition log.
    /// A successful runtime activation is not enough to report Active: every
    /// dependency tracked by the shared health monitor must also be Healthy,
    /// and the monitor's own audit path must still be trustworthy.
    pub fn reconcile(&mut self) -> ShieldProtectionState {
        let previous = self.state;
        if self.settings.settings().is_enabled() {
            self.state = ShieldProtectionState::Starting;
            self.state = match self.runtime.activate(self.settings.settings()) {
                Ok(()) => self
                    .degraded_dependency_state()
                    .unwrap_or(ShieldProtectionState::Active),
                Err(reason) => ShieldProtectionState::Degraded(reason),
            };
        } else {
            self.state = ShieldProtectionState::Stopping;
            self.state = match self.runtime.deactivate() {
                Ok(()) => ShieldProtectionState::Disabled,
                Err(_) => {
                    ShieldProtectionState::Degraded(ShieldProtectionDegradation::ShutdownIncomplete)
                }
            };
        }

        self.publish_transition(previous, self.state);
        self.state
    }
}
