// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Shield Shell service manager
// Copyright (C) 2027 Alessandro Ceccarelli

//! Owns the session runtime directory and delegates Shield lifecycle to its supervisor.

use std::{io, path::PathBuf, sync::Arc};

use aurea_desktop_api::{
    application::PermissionBroker,
    security::{ShieldProtectionPreferencesController, ShieldProtectionSettings, ShieldProtectionStatusController},
};
use aurea_security::ShieldPersistence;
use aurea_storage_local::LocalStorageBackend;

use super::{ShieldRuntimeDirectory, supervisor::ShieldSupervisorHandle};

/// Owns Shield's session-scoped runtime resources.
pub(super) struct ShieldServicesManager {
    // Keep the validated private runtime directory alive for the full socket
    // service lifetime; the IPC server owns removal of the socket itself.
    _runtime_directory: ShieldRuntimeDirectory,
    supervisor: ShieldSupervisorHandle,
    status: ShieldProtectionStatusController,
    preferences: ShieldProtectionPreferencesController,
}

impl ShieldServicesManager {
    /// Opens durable state and starts the supervisor-managed service.
    pub(super) fn start(permissions: Arc<dyn PermissionBroker>) -> io::Result<Self> {
        let runtime_directory = ShieldRuntimeDirectory::open()?;
        let socket_path = runtime_directory.socket_path();
        let backend = LocalStorageBackend::new(shield_data_root()?)
            .map_err(|error| io::Error::other(format!("Shield storage unavailable: {error:?}")))?;
        let (settings, journal) = ShieldPersistence::open(&backend)
            .map_err(|error| io::Error::other(format!("Shield persistence unavailable: {error}")))?
            .into_parts();

        let status = ShieldProtectionStatusController::new();
        let preferences = ShieldProtectionPreferencesController::new(settings.settings());
        let supervisor = ShieldSupervisorHandle::start(
            socket_path,
            settings,
            journal,
            permissions,
            status.clone(),
            preferences.clone(),
        )?;

        Ok(Self {
            _runtime_directory: runtime_directory,
            supervisor,
            status,
            preferences,
        })
    }

    /// Returns the shared effective-state publication source.
    pub(crate) fn status_controller(&self) -> ShieldProtectionStatusController {
        self.status.clone()
    }

    /// Returns the revisioned persisted-preference publication source.
    pub(crate) fn preferences_controller(&self) -> ShieldProtectionPreferencesController {
        self.preferences.clone()
    }

    /// Requests an orderly profile/preference transition through the supervisor.
    pub(crate) fn request_reconfigure(
        &self,
        settings: ShieldProtectionSettings,
    ) -> io::Result<std::sync::mpsc::Receiver<io::Result<()>>> {
        self.supervisor.request_reconfigure(settings)
    }

    /// Requests orderly IPC drain and Shield scan drain, then joins the worker.
    pub(crate) fn stop(&mut self) -> io::Result<()> {
        self.supervisor.stop()
    }
}

impl Drop for ShieldServicesManager {
    fn drop(&mut self) {
        if let Err(error) = self.stop() {
            eprintln!("AureaOS: Shield shutdown incomplete: {error}");
        }
    }
}

fn shield_data_root() -> io::Result<PathBuf> {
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
