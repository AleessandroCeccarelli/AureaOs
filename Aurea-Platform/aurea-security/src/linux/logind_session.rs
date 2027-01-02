// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — systemd-logind peer session resolver
// Copyright (C) 2026 Alessandro Ceccarelli

//! Resolves Unix socket peers to active local login sessions through
//! systemd-logind. Session identifiers and ownership are never accepted from
//! the IPC client.

use std::sync::Arc;

use aurea_desktop_api::application::{
    IdentityResolutionError, UnixPeerCredentials, UnixPeerSessionProvider,
};
use zbus::{
    blocking::{Connection, Proxy},
    zvariant::OwnedObjectPath,
};

use super::LinuxProcessIdentityResolver;

const LOGIND_DESTINATION: &str = "org.freedesktop.login1";
const LOGIND_MANAGER_PATH: &str = "/org/freedesktop/login1";
const LOGIND_MANAGER_INTERFACE: &str = "org.freedesktop.login1.Manager";
const LOGIND_SESSION_INTERFACE: &str = "org.freedesktop.login1.Session";

/// Trusted system-bus adapter for active local user-session ownership.
pub struct LogindUnixPeerSessionProvider {
    connection: Arc<Connection>,
    processes: LinuxProcessIdentityResolver,
}

impl LogindUnixPeerSessionProvider {
    /// Connects to the system bus. Construct this inside the trusted Shield
    /// service, never in an application process.
    pub fn connect() -> Result<Self, LogindSessionProviderError> {
        let connection =
            Connection::system().map_err(|_| LogindSessionProviderError::SystemBusUnavailable)?;
        Ok(Self {
            connection: Arc::new(connection),
            processes: LinuxProcessIdentityResolver::new(),
        })
    }

    /// Resolves the logind session containing the trusted calling process.
    /// The PID and credentials are obtained locally from the kernel, never from IPC.
    pub fn current_session_id(&self) -> Result<String, IdentityResolutionError> {
        let process_id = std::process::id();
        let user_id = unsafe { nix::libc::geteuid() };
        let group_id = unsafe { nix::libc::getegid() };
        let credentials = self
            .processes
            .capture_wayland_peer(process_id, user_id, group_id)
            .map_err(|_| IdentityResolutionError::ProcessExited)?;
        self.session_for_peer(credentials)
    }

    fn verify_process_instance(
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

    fn resolve_logind_session(
        &self,
        credentials: UnixPeerCredentials,
    ) -> Result<String, IdentityResolutionError> {
        let manager = Proxy::new(
            self.connection.as_ref(),
            LOGIND_DESTINATION,
            LOGIND_MANAGER_PATH,
            LOGIND_MANAGER_INTERFACE,
        )
        .map_err(|_| IdentityResolutionError::SessionUnavailable)?;

        let session_path: OwnedObjectPath = manager
            .call("GetSessionByPID", &(credentials.process_id))
            .map_err(|_| IdentityResolutionError::SessionUnavailable)?;

        let session = Proxy::new(
            self.connection.as_ref(),
            LOGIND_DESTINATION,
            session_path.as_str(),
            LOGIND_SESSION_INTERFACE,
        )
        .map_err(|_| IdentityResolutionError::SessionUnavailable)?;

        let id: String = session
            .get_property("Id")
            .map_err(|_| IdentityResolutionError::SessionUnavailable)?;
        let (session_uid, _user_path): (u32, OwnedObjectPath) = session
            .get_property("User")
            .map_err(|_| IdentityResolutionError::SessionUnavailable)?;
        let active: bool = session
            .get_property("Active")
            .map_err(|_| IdentityResolutionError::SessionUnavailable)?;
        let remote: bool = session
            .get_property("Remote")
            .map_err(|_| IdentityResolutionError::SessionUnavailable)?;
        let class: String = session
            .get_property("Class")
            .map_err(|_| IdentityResolutionError::SessionUnavailable)?;

        if session_uid != credentials.user_id
            || !active
            || remote
            || class != "user"
            || id.is_empty()
            || id.len() > 128
            || id.chars().any(char::is_control)
        {
            return Err(IdentityResolutionError::SessionUnavailable);
        }

        Ok(id)
    }
}

impl UnixPeerSessionProvider for LogindUnixPeerSessionProvider {
    fn session_for_peer(
        &self,
        credentials: UnixPeerCredentials,
    ) -> Result<String, IdentityResolutionError> {
        if credentials.process_id == 0 || credentials.process_start_time == 0 {
            return Err(IdentityResolutionError::ProcessExited);
        }

        // Bracket the logind lookup with process-instance checks. This does
        // not pin the PID like pidfd, but rejects reuse observed across the
        // authoritative session query.
        self.verify_process_instance(credentials)?;
        let session_id = self.resolve_logind_session(credentials)?;
        self.verify_process_instance(credentials)?;

        Ok(session_id)
    }
}

/// Failure to establish the trusted system-bus connection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogindSessionProviderError {
    SystemBusUnavailable,
}
