// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Linux installed application identity resolver
// Copyright (C) 2026 Alessandro Ceccarelli

//! Binds a kernel-authenticated process to one trusted installed application
//! record. Package/manifest metadata is supplied by a privileged catalog
//! adapter; process identity and executable attribution are verified here.

use std::{
    io,
    path::{Path, PathBuf},
};

use aurea_desktop_api::application::{
    IdentityResolutionError, InstalledApplicationIdentity, InstalledUnixApplicationResolver,
    UnixPeerCredentials,
};

use super::LinuxProcessIdentityResolver;

const PROCFS_ROOT: &str = "/proc";
const MAX_EXECUTABLE_PATH_BYTES: usize = 4096;

/// One installed application record matched to an exact executable path.
///
/// Implementations must read only root-owned, non-user-writable package or
/// installer metadata and must validate the application manifest before
/// returning it. They must not infer capabilities from desktop files or
/// process arguments.
pub trait TrustedInstalledApplicationCatalog: Send + Sync {
    fn resolve_executable(
        &self,
        executable: &Path,
        user_id: u32,
        session_id: &str,
    ) -> io::Result<Vec<InstalledApplicationIdentity>>;
}

/// Linux resolver that verifies a live process before consulting the
/// trusted installed-application catalog.
pub struct LinuxInstalledUnixApplicationResolver {
    catalog: Box<dyn TrustedInstalledApplicationCatalog>,
    processes: LinuxProcessIdentityResolver,
}

impl LinuxInstalledUnixApplicationResolver {
    pub fn new(catalog: Box<dyn TrustedInstalledApplicationCatalog>) -> Self {
        Self {
            catalog,
            processes: LinuxProcessIdentityResolver::new(),
        }
    }

    fn executable_for_pid(&self, pid: u32) -> Result<PathBuf, IdentityResolutionError> {
        let path = std::fs::read_link(format!("{PROCFS_ROOT}/{pid}/exe"))
            .map_err(|_| IdentityResolutionError::ProcessExited)?;
        if !path.is_absolute()
            || path.as_os_str().as_encoded_bytes().is_empty()
            || path.as_os_str().as_encoded_bytes().len() > MAX_EXECUTABLE_PATH_BYTES
            || path.to_string_lossy().ends_with(" (deleted)")
        {
            return Err(IdentityResolutionError::ApplicationNotInstalled);
        }
        Ok(path)
    }

    fn verify_peer(
        &self,
        credentials: UnixPeerCredentials,
    ) -> Result<(), IdentityResolutionError> {
        let identity = self
            .processes
            .resolve(credentials.process_id)
            .map_err(|_| IdentityResolutionError::ProcessExited)?;
        if identity.process_start_time() != credentials.process_start_time
            || identity.uid() != credentials.user_id
            || identity.gid() != credentials.group_id
        {
            return Err(IdentityResolutionError::ProcessExited);
        }
        Ok(())
    }
}

impl InstalledUnixApplicationResolver for LinuxInstalledUnixApplicationResolver {
    fn resolve_process(
        &self,
        credentials: UnixPeerCredentials,
        session_id: &str,
    ) -> Result<InstalledApplicationIdentity, IdentityResolutionError> {
        if credentials.process_id == 0
            || credentials.process_start_time == 0
            || session_id.is_empty()
            || session_id.len() > 128
            || session_id.chars().any(char::is_control)
        {
            return Err(IdentityResolutionError::ProcessExited);
        }

        self.verify_peer(credentials)?;
        let executable = self.executable_for_pid(credentials.process_id)?;
        let mut matches = self
            .catalog
            .resolve_executable(&executable, credentials.user_id, session_id)
            .map_err(|_| IdentityResolutionError::ApplicationNotInstalled)?;
        self.verify_peer(credentials)?;

        match matches.len() {
            0 => Err(IdentityResolutionError::ApplicationNotInstalled),
            1 => Ok(matches.remove(0)),
            _ => Err(IdentityResolutionError::AmbiguousApplicationIdentity),
        }
    }
}
