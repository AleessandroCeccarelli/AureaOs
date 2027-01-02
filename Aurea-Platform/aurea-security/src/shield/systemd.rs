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
        Arc,
        atomic::AtomicBool,
    },
    time::Duration,
};

use aurea_desktop_api::security::{ShieldProtectionDegradation, ShieldProtectionSettings};
use zbus::blocking::{Connection, Proxy};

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
const CLAMAV_DATABASE_DIRECTORY: &str = "/var/lib/clamav";

/// Controls Aurea Shield's packaged ClamAV units through systemd's native API.
pub struct SystemdShieldRuntime {
    connection: Connection,
    scans: Arc<ScanCoordinator>,
    clamd: ClamdClient,
    health: Option<Arc<ShieldDependencyHealthMonitor>>,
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
        let connection =
            Connection::system().map_err(|_| ShieldRuntimeConnectionError::SystemBusUnavailable)?;
        Ok(Self {
            connection,
            scans,
            clamd: ClamdClient::new(),
            health,
        })
    }

    fn observe_health(&self, dependency: ShieldDependency, state: ShieldDependencyHealth) {
        if let Some(health) = &self.health {
            let _ = health.observe(dependency, state);
        }
    }

    fn has_clamav_database(&self) -> bool {
        fs::read_dir(CLAMAV_DATABASE_DIRECTORY)
            .ok()
            .into_iter()
            .flatten()
            .filter_map(Result::ok)
            .any(|entry| {
                let name = entry.file_name();
                let name = name.to_string_lossy();
                ["daily", "main", "bytecode"].iter().any(|database| {
                    name.starts_with(database) && (name.ends_with(".cvd") || name.ends_with(".cld"))
                })
            })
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
        // A disabled user preference must never start the scanner or reopen
        // admission. Reuse the normal drain/ownership-aware deactivation path
        // so a scanner previously started by Shield is stopped safely while
        // an administrator-owned pre-existing scanner remains untouched.
        if !settings.is_enabled() {
            return self.deactivate();
        }

        // Fedora owns FreshClam independently. Shield consumes the installed
        // database but never starts, stops or reschedules the updater.
        if self.has_clamav_database() {
            self.observe_health(
                ShieldDependency::ThreatDatabase,
                ShieldDependencyHealth::Healthy,
            );
        } else {
            self.observe_health(
                ShieldDependency::ThreatDatabase,
                ShieldDependencyHealth::Unavailable,
            );
            return Err(ShieldProtectionDegradation::ThreatDatabaseUnavailable);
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
            );
            return Err(ShieldProtectionDegradation::ScannerUnavailable);
        }
        match self.clamd.ping() {
            Ok(()) => {
                self.observe_health(ShieldDependency::Scanner, ShieldDependencyHealth::Healthy)
            }
            Err(_) => {
                self.observe_health(
                    ShieldDependency::Scanner,
                    ShieldDependencyHealth::Unavailable,
                );
                return Err(ShieldProtectionDegradation::ScannerUnavailable);
            }
        }

        // New requests are accepted only after systemd confirms ClamD active.
        if !self.scans.is_accepting() && !self.scans.resume_admission() {
            return Err(ShieldProtectionDegradation::ResourcePressure);
        }
        Ok(())
    }

    fn deactivate(&self) -> Result<(), ShieldProtectionDegradation> {
        // FreshClam is a Fedora-managed system service and is deliberately
        // independent from Shield's enable/disable preference.
        // Keep ClamD alive if outstanding scans cannot be drained safely.
        if !self.scans.pause_and_drain(SCAN_DRAIN_TIMEOUT) {
            return Err(ShieldProtectionDegradation::ShutdownIncomplete);
        }

        // ClamD lifecycle belongs to the system service manager, not the
        // unprivileged Shell session. Shield only drains its own scan work.

        Ok(())
    }
}
