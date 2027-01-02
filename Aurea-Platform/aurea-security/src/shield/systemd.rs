// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Shield systemd lifecycle adapter
// Copyright (C) 2026 Alessandro Ceccarelli

//! Read-only systemd observation adapter for the packaged ClamAV service.
//!
//! Shell has no authority to start or stop system units. All blocking D-Bus
//! calls must run on a dedicated service worker, not a compositor/UI event loop.

use std::{
    fs,
    sync::{
        Arc, Mutex,
        atomic::AtomicBool,
    },
    time::Duration,
};

use aurea_desktop_api::security::{ShieldProtectionDegradation, ShieldProtectionSettings};
use zbus::{blocking::{Connection, Proxy}, zvariant::OwnedObjectPath};

use crate::{
    ClamdClient, ScanCoordinator, ShieldDependency, ShieldDependencyHealth,
    ShieldDependencyHealthMonitor, ShieldRuntime,
};

const SYSTEMD_DESTINATION: &str = "org.freedesktop.systemd1";
const SYSTEMD_MANAGER_PATH: &str = "/org/freedesktop/systemd1";
const SYSTEMD_MANAGER_INTERFACE: &str = "org.freedesktop.systemd1.Manager";
const SYSTEMD_UNIT_INTERFACE: &str = "org.freedesktop.systemd1.Unit";

const CLAMD_UNIT: &str = "clamd@scan.service";

const SCAN_DRAIN_TIMEOUT: Duration = Duration::from_secs(35);
const SYSTEMD_METHOD_TIMEOUT: Duration = Duration::from_secs(2);
const CLAMAV_DATABASE_DIRECTORY: &str = "/var/lib/clamav";

/// Observes the system-managed ClamAV unit through systemd's native API.
pub struct SystemdShieldRuntime {
    connection: Connection,
    scans: Arc<ScanCoordinator>,
    clamd: ClamdClient,
    health: Option<Arc<ShieldDependencyHealthMonitor>>,
    lifecycle_lock: Mutex<()>,
}

impl SystemdShieldRuntime {
    /// Connects to the system bus. Call only from the trusted service context.
    pub fn connect(scans: Arc<ScanCoordinator>) -> Result<Self, ShieldRuntimeConnectionError> {
        Self::connect_inner(scans, None)
    }

    /// Connects the runtime to the shared durable dependency-health monitor.
    pub fn connect_with_health_monitor(
        scans: Arc<ScanCoordinator>,
        health: Arc<ShieldDependencyHealthMonitor>,
    ) -> Result<Self, ShieldRuntimeConnectionError> {
        Self::connect_inner(scans, Some(health))
    }

    fn connect_inner(
        scans: Arc<ScanCoordinator>,
        health: Option<Arc<ShieldDependencyHealthMonitor>>,
    ) -> Result<Self, ShieldRuntimeConnectionError> {
        // Apply a connection-wide deadline to every systemd method call.
        // A missing/unresponsive system manager must degrade Shield rather
        // than pinning the dedicated health worker indefinitely.
        let connection = zbus::blocking::connection::Builder::system()
            .method_timeout(SYSTEMD_METHOD_TIMEOUT)
            .build()
            .map_err(|_| ShieldRuntimeConnectionError::SystemBusUnavailable)?;
        Ok(Self {
            connection,
            scans,
            clamd: ClamdClient::new(),
            health,
            lifecycle_lock: Mutex::new(()),
        })
    }

    fn observe_health(
        &self,
        dependency: ShieldDependency,
        state: ShieldDependencyHealth,
    ) -> Result<(), ShieldProtectionDegradation> {
        if let Some(health) = &self.health {
            health.observe(dependency, state).map_err(|_| {
                ShieldProtectionDegradation::AuditEventLoss
            })?;
            if !health.audit_recording_healthy() {
                return Err(ShieldProtectionDegradation::AuditEventLoss);
            }
        }
        Ok(())
    }

    fn has_clamav_database(&self) -> std::io::Result<bool> {
        let entries = fs::read_dir(CLAMAV_DATABASE_DIRECTORY)?;
        let mut has_main = false;
        let mut has_daily = false;

        for entry in entries {
            let entry = entry?;
            // Database candidates must be regular files. Do not follow a
            // symlink placed in the system database directory.
            if !entry.file_type()?.is_file() {
                continue;
            }

            let name = entry.file_name();
            let name = name.to_string_lossy();
            let is_database_file = name.ends_with(".cvd") || name.ends_with(".cld");
            if !is_database_file {
                continue;
            }

            has_main |= name.starts_with("main.");
            has_daily |= name.starts_with("daily.");
        }

        // A single arbitrary database file is not enough to establish a
        // usable signature set. Main and daily databases are both required.
        Ok(has_main && has_daily)
    }

    fn manager(&self) -> Result<Proxy<'_>, zbus::Error> {
        Proxy::new(
            &self.connection,
            SYSTEMD_DESTINATION,
            SYSTEMD_MANAGER_PATH,
            SYSTEMD_MANAGER_INTERFACE,
        )
    }

    fn unit_property(&self, unit: &str, property: &str) -> Result<String, zbus::Error> {
        let manager = self.manager()?;
        let path: OwnedObjectPath = manager.call("GetUnit", &(unit,))?;
        let proxy = Proxy::new(
            &self.connection,
            SYSTEMD_DESTINATION,
            path.as_str(),
            SYSTEMD_UNIT_INTERFACE,
        )?;
        proxy.get_property(property)
    }

}

/// Failure to establish the trusted system-bus connection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShieldRuntimeConnectionError {
    SystemBusUnavailable,
}

impl ShieldRuntime for SystemdShieldRuntime {
    fn activate(
        &self,
        settings: ShieldProtectionSettings,
    ) -> Result<(), ShieldProtectionDegradation> {
        let _lifecycle = self.lifecycle_lock.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if !settings.is_enabled() {
            return self.deactivate_inner();
        }

        // A failed revalidation must close admission even when a previous
        // activation had already opened it. Never leave scans running against
        // a database or daemon whose current health is no longer established.
        match self.activate_enabled() {
            Ok(()) => Ok(()),
            Err(degradation) => {
                self.deactivate_inner()?;
                Err(degradation)
            }
        }
    }

    fn deactivate(&self) -> Result<(), ShieldProtectionDegradation> {
        let _lifecycle = self.lifecycle_lock.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        self.deactivate_inner()
    }
}

impl SystemdShieldRuntime {
    fn deactivate_inner(&self) -> Result<(), ShieldProtectionDegradation> {
        // FreshClam and ClamD are managed by the system service layer and are
        // independent from Shield's user preference. Keep scan admission
        // closed if outstanding work cannot be drained safely.
        if !self.scans.pause_and_drain(SCAN_DRAIN_TIMEOUT) {
            return Err(ShieldProtectionDegradation::ShutdownIncomplete);
        }

        Ok(())
    }
}

impl SystemdShieldRuntime {
    fn activate_enabled(&self) -> Result<(), ShieldProtectionDegradation> {
        // A failed durable scan-finding write is a permanent loss of the
        // audit guarantee for this coordinator lifetime. Do not keep or
        // reopen admission merely because ClamD and its database are healthy.
        if self.scans.audit_recording_healthy() == Some(false) {
            return Err(ShieldProtectionDegradation::AuditEventLoss);
        }

        // Fedora owns FreshClam independently. Shield consumes the installed
        // database but never starts, stops or reschedules the updater.
        match self.has_clamav_database() {
            Ok(true) => self.observe_health(
                ShieldDependency::ThreatDatabase,
                ShieldDependencyHealth::Healthy,
            )?,
            Ok(false) | Err(_) => {
                self.observe_health(
                    ShieldDependency::ThreatDatabase,
                    ShieldDependencyHealth::Unavailable,
                )?;
                return Err(ShieldProtectionDegradation::ThreatDatabaseUnavailable);
            }
        }

        // Shell runs as the desktop user and must not gain broad systemd
        // unit-management authority. ClamD is provisioned and lifecycle-managed
        // by the trusted system service layer; Shield only observes it.
        let active = self
            .unit_property(CLAMD_UNIT, "ActiveState")
            .is_ok_and(|state| state == "active");
        if !active {
            self.observe_health(
                ShieldDependency::Scanner,
                ShieldDependencyHealth::Unavailable,
            )?;
            return Err(ShieldProtectionDegradation::ScannerUnavailable);
        }
        match self.clamd.ping() {
            Ok(()) => {
                self.observe_health(ShieldDependency::Scanner, ShieldDependencyHealth::Healthy)?
            }
            Err(_) => {
                self.observe_health(
                    ShieldDependency::Scanner,
                    ShieldDependencyHealth::Unavailable,
                )?;
                return Err(ShieldProtectionDegradation::ScannerUnavailable);
            }
        }

        // New requests are accepted only after systemd reports ClamD active and
        // the daemon's own protocol health check succeeds.
        if !self.scans.is_accepting() && !self.scans.resume_admission() {
            return Err(ShieldProtectionDegradation::ResourcePressure);
        }
        Ok(())
    }
}
