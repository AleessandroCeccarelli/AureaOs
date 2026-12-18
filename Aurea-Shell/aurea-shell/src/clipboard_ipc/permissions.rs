// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2026 Alessandro Ceccarelli

//! The permission broker that authorizes Clipboard operations.

use std::{io, path::PathBuf, sync::Arc};

use aurea_desktop_api::application::{
    ApplicationCapability, CapabilityPolicy, CapabilityRule, PermissionBroker,
    PermissionBrokerService, PermissionConsent,
};
use aurea_security::{
    RandomPermissionGrantIdGenerator, StorageGrantRepository, SystemPermissionClock,
};
use aurea_storage_local::LocalStorageBackend;

/// Copying is allowed once an application declares it; reading what other
/// applications copied needs the user's decision in the AureaOS consent UI.
fn clipboard_policy() -> CapabilityPolicy {
    let mut policy = CapabilityPolicy::new();
    policy.set_rule(
        ApplicationCapability::ClipboardWrite,
        CapabilityRule::AllowWithoutConsent,
    );
    policy.set_rule(
        ApplicationCapability::ClipboardRead,
        CapabilityRule::RequireUserConsent,
    );
    policy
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

/// Builds the broker with durable grants in the user's protected storage.
pub(super) fn broker(
    consent: Arc<dyn PermissionConsent>,
) -> Result<Arc<dyn PermissionBroker>, String> {
    let root = grants_root().map_err(|error| error.to_string())?;
    let backend = LocalStorageBackend::new(root)
        .map_err(|error| format!("permission storage unavailable: {error:?}"))?;
    let repository = StorageGrantRepository::open(&backend)
        .map_err(|error| format!("permission grants unavailable: {error:?}"))?;
    Ok(Arc::new(PermissionBrokerService::new(
        clipboard_policy(),
        Arc::new(repository),
        Arc::new(SystemPermissionClock),
        Arc::new(RandomPermissionGrantIdGenerator),
        consent,
    )))
}
