// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2027 Alessandro Ceccarelli

//! Creates the one session-wide broker using canonical system policy and
//! the authoritative durable grant repository.

use std::{io, path::PathBuf, sync::Arc};

use aurea_desktop_api::application::{
    PermissionBroker, PermissionBrokerAdministration, PermissionBrokerService, PermissionConsent,
};
use aurea_security::{
    RandomPermissionGrantIdGenerator, StorageGrantRepository, SystemPermissionClock,
};
use aurea_storage_local::LocalStorageBackend;

/// Owns the sole application permission broker for one desktop session.
pub struct SystemPermissionManager {
    broker: Arc<dyn PermissionBroker>,
    administration: Arc<dyn PermissionBrokerAdministration>,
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

        let broker = Arc::new(PermissionBrokerService::new(
            Arc::new(repository),
            Arc::new(SystemPermissionClock),
            Arc::new(RandomPermissionGrantIdGenerator),
            consent,
        ));
        let administration: Arc<dyn PermissionBrokerAdministration> = Arc::clone(&broker)
            as Arc<dyn PermissionBrokerAdministration>;
        let broker: Arc<dyn PermissionBroker> = broker;

        Ok(Self {
            broker,
            administration,
        })
    }

    /// Clones the shared broker handle; it does not create another authority.
    pub fn broker(&self) -> Arc<dyn PermissionBroker> {
        Arc::clone(&self.broker)
    }

    /// Clones the privileged lifecycle handle for trusted Shell session teardown.
    /// This handle is never passed to application-facing IPC adapters.
    pub fn administration(&self) -> Arc<dyn PermissionBrokerAdministration> {
        Arc::clone(&self.administration)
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
