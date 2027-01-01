// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2027 Alessandro Ceccarelli

//! Clipboard uses the canonical system capability policy and shared broker.

use std::{io, path::PathBuf, sync::Arc};

use aurea_desktop_api::application::{
    PermissionBroker, PermissionBrokerService, PermissionConsent,
};
use aurea_desktop_api::system_policy::AUREAOS_SYSTEM_POLICY;
use aurea_security::{
    RandomPermissionGrantIdGenerator, StorageGrantRepository, SystemPermissionClock,
};
use aurea_storage_local::LocalStorageBackend;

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

/// Builds the Clipboard broker using the canonical system capability policy
/// and the existing durable grant repository.
pub(super) fn broker(
    consent: Arc<dyn PermissionConsent>,
) -> Result<Arc<dyn PermissionBroker>, String> {
    let root = grants_root().map_err(|error| error.to_string())?;
    let backend = LocalStorageBackend::new(root)
        .map_err(|error| format!("permission storage unavailable: {error:?}"))?;
    let repository = StorageGrantRepository::open(&backend)
        .map_err(|error| format!("permission grants unavailable: {error:?}"))?;
    Ok(Arc::new(PermissionBrokerService::new(
        AUREAOS_SYSTEM_POLICY.capability_policy().clone(),
        Arc::new(repository),
        Arc::new(SystemPermissionClock),
        Arc::new(RandomPermissionGrantIdGenerator),
        consent,
    )))
}
