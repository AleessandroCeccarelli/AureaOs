// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2027 Alessandro Ceccarelli

//! Creates the one session-wide broker using canonical system policy and
//! the authoritative durable grant repository.

use std::{io, path::PathBuf, sync::Arc};

use aurea_desktop_api::{
    application::{PermissionBroker, PermissionBrokerService, PermissionConsent},
    system_policy::AUREAOS_SYSTEM_POLICY,
};
use aurea_security::{
    RandomPermissionGrantIdGenerator, StorageGrantRepository, SystemPermissionClock,
};
use aurea_storage_local::LocalStorageBackend;

/// Owns the sole application permission broker for one desktop session.
pub struct SystemPermissionManager {
    broker: Arc<dyn PermissionBroker>,
}

impl SystemPermissionManager {
    /// Opens authoritative grant storage and creates one broker for the
    /// session. Failure is propagated; callers must not create local brokers.
    pub fn start(consent: Arc<dyn PermissionConsent>) -> Result<Self, String> {
        let root = grants_root().map_err(|error| error.to_string())?;
        let backend = LocalStorageBackend::new(root)
            .map_err(|error| format!("permission storage unavailable: {error:?}"))?;
        let repository = StorageGrantRepository::open(&backend)
            .map_err(|error| format!("permission grants unavailable: {error:?}"))?;

        let broker = PermissionBrokerService::new(
            AUREAOS_SYSTEM_POLICY.capability_policy().clone(),
            Arc::new(repository),
            Arc::new(SystemPermissionClock),
            Arc::new(RandomPermissionGrantIdGenerator),
            consent,
        );

        Ok(Self {
            broker: Arc::new(broker),
        })
    }

    /// Clones the shared broker handle; it does not create another authority.
    pub fn broker(&self) -> Arc<dyn PermissionBroker> {
        Arc::clone(&self.broker)
    }
}

fn grants_root() -> io::Result<PathBuf> {
    let data_home = match std::env::var_os("XDG_DATA_HOME") {
        Some(path) if !path.is_empty() => PathBuf::from(path),
        _ => PathBuf::from(
            std::env::var_os("HOME")
                .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "HOME is not set"))?,
        )
        .join(".local/share"),
    };
    Ok(data_home.join("aureaos").join("security"))
}
