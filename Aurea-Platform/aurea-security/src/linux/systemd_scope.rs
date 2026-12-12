// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — systemd cgroup unit corroboration
// Copyright (C) 2026 Alessandro Ceccarelli

//! Corroborates procfs-derived cgroup unit candidates against systemd's
//! authoritative Unit.ControlGroup and ActiveState properties.
//!
//! Candidate names are never accepted as proof by themselves. This adapter
//! performs blocking system-bus calls and must run on a dedicated Shield
//! worker, never on a compositor or UI event loop.

use std::sync::Arc;

use zbus::{
    blocking::{Connection, Proxy},
    zvariant::OwnedObjectPath,
};

use super::LinuxProcessApplicationEvidence;

const SYSTEMD_DESTINATION: &str = "org.freedesktop.systemd1";
const SYSTEMD_MANAGER_PATH: &str = "/org/freedesktop/systemd1";
const SYSTEMD_MANAGER_INTERFACE: &str = "org.freedesktop.systemd1.Manager";
const SYSTEMD_UNIT_INTERFACE: &str = "org.freedesktop.systemd1.Unit";

/// A systemd unit whose cgroup and active state were corroborated by D-Bus.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VerifiedSystemdUnit {
    pub name: String,
    pub control_group: String,
    pub active_state: String,
}

/// Read-only systemd manager adapter for trusted process attribution.
pub struct SystemdCgroupUnitResolver {
    connection: Arc<Connection>,
}

impl SystemdCgroupUnitResolver {
    /// Connects to the system bus. Construct this in the trusted Shield
    /// service and invoke it only from a dedicated blocking worker.
    pub fn connect() -> Result<Self, SystemdCgroupUnitResolverError> {
        let connection = Connection::system()
            .map_err(|_| SystemdCgroupUnitResolverError::SystemBusUnavailable)?;
        Ok(Self {
            connection: Arc::new(connection),
        })
    }

    /// Returns only active units whose systemd-owned ControlGroup exactly
    /// contains one of the process's kernel-reported cgroup paths.
    ///
    /// Missing candidate units are ignored because cgroup paths may include
    /// transient ancestors that are not systemd units. D-Bus/property errors
    /// for a unit that systemd resolves are treated as failures, not evidence.
    pub fn resolve_active_units(
        &self,
        evidence: &LinuxProcessApplicationEvidence,
    ) -> Result<Vec<VerifiedSystemdUnit>, SystemdCgroupUnitResolverError> {
        let manager = Proxy::new(
            self.connection.as_ref(),
            SYSTEMD_DESTINATION,
            SYSTEMD_MANAGER_PATH,
            SYSTEMD_MANAGER_INTERFACE,
        )
        .map_err(|_| SystemdCgroupUnitResolverError::ManagerUnavailable)?;

        let mut verified = Vec::new();
        for candidate in &evidence.systemd_unit_candidates {
            let unit_path: OwnedObjectPath = match manager.call("GetUnit", &(candidate.as_str())) {
                Ok(path) => path,
                Err(_) => continue,
            };
            let unit = Proxy::new(
                self.connection.as_ref(),
                SYSTEMD_DESTINATION,
                unit_path.as_str(),
                SYSTEMD_UNIT_INTERFACE,
            )
            .map_err(|_| SystemdCgroupUnitResolverError::UnitPropertiesUnavailable)?;

            let name: String = unit
                .get_property("Id")
                .map_err(|_| SystemdCgroupUnitResolverError::UnitPropertiesUnavailable)?;
            let control_group: String = unit
                .get_property("ControlGroup")
                .map_err(|_| SystemdCgroupUnitResolverError::UnitPropertiesUnavailable)?;
            let active_state: String = unit
                .get_property("ActiveState")
                .map_err(|_| SystemdCgroupUnitResolverError::UnitPropertiesUnavailable)?;

            if name != *candidate
                || control_group.is_empty()
                || !control_group.starts_with('/')
                || control_group.chars().any(char::is_control)
                || active_state != "active"
                || !evidence.cgroup_membership.lines().any(|line| {
                    let Some(path) = line.splitn(3, ':').nth(2) else {
                        return false;
                    };
                    path == control_group
                        || path
                            .strip_prefix(&control_group)
                            .is_some_and(|suffix| suffix.starts_with('/'))
                })
            {
                continue;
            }

            verified.push(VerifiedSystemdUnit {
                name,
                control_group,
                active_state,
            });
        }

        Ok(verified)
    }
}

/// Failure to corroborate systemd cgroup membership.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SystemdCgroupUnitResolverError {
    SystemBusUnavailable,
    ManagerUnavailable,
    UnitPropertiesUnavailable,
}
