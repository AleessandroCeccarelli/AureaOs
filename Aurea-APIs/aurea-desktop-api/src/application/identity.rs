// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — authenticated application identity resolution
// Copyright (C) 2026 Alessandro Ceccarelli

//! Trusted transport-to-application identity resolution contracts.
//!
//! The resolver is intended to run inside the trusted desktop service process.
//! It must receive the unique sender name taken from the incoming D-Bus
//! message, never from a method argument supplied by the application.

use super::{ApplicationCapability, ApplicationId, AuthenticatedApplication};

/// Maximum accepted length for a D-Bus unique connection name.
pub const MAX_BUS_SENDER_BYTES: usize = 255;

/// Credentials returned by the trusted D-Bus daemon for a unique sender.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BusPeerCredentials {
    pub user_id: u32,
    pub process_id: u32,
}

/// Installed application identity resolved from trusted OS metadata.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstalledApplicationIdentity {
    pub application_id: ApplicationId,
    pub declared_capabilities: Vec<ApplicationCapability>,
}

/// Errors from transport identity resolution.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IdentityResolutionError {
    InvalidBusSender,
    PeerUnavailable,
    CredentialsUnavailable,
    ProcessExited,
    ApplicationNotInstalled,
    AmbiguousApplicationIdentity,
    SessionUnavailable,
}

/// Queries credentials for a D-Bus unique sender.
///
/// Implementations must use the bus daemon's credential API. They must not
/// accept UID/PID values supplied by the remote application.
pub trait BusCredentialProvider: Send + Sync {
    fn credentials_for_sender(
        &self,
        unique_sender: &str,
    ) -> Result<BusPeerCredentials, IdentityResolutionError>;
}

/// Resolves a process to one installed application identity.
///
/// Implementations should use trusted system metadata such as Flatpak
/// application metadata and systemd user scopes. They must verify that the
/// process UID belongs to the supplied user session and defend against PID
/// reuse by validating the process instance (for example with pidfd and
/// process start-time metadata). If multiple installed applications could
/// own the process, resolution must fail closed.
pub trait InstalledApplicationResolver: Send + Sync {
    fn resolve_process(
        &self,
        credentials: BusPeerCredentials,
        session_id: &str,
    ) -> Result<InstalledApplicationIdentity, IdentityResolutionError>;
}

/// Creates authenticated caller contexts from D-Bus message sender identity.
///
/// This is a trusted-service helper, not an application-facing API. The
/// caller must pass the sender extracted from the received D-Bus message.
pub struct AuthenticatedCallerResolver {
    credentials: Box<dyn BusCredentialProvider>,
    applications: Box<dyn InstalledApplicationResolver>,
}

impl AuthenticatedCallerResolver {
    pub fn new(
        credentials: Box<dyn BusCredentialProvider>,
        applications: Box<dyn InstalledApplicationResolver>,
    ) -> Self {
        Self {
            credentials,
            applications,
        }
    }

    pub fn resolve(
        &self,
        message_sender: &str,
        session_id: &str,
    ) -> Result<AuthenticatedApplication, IdentityResolutionError> {
        if !is_valid_unique_sender(message_sender) {
            return Err(IdentityResolutionError::InvalidBusSender);
        }
        if session_id.is_empty()
            || session_id.len() > 128
            || session_id.chars().any(char::is_control)
        {
            return Err(IdentityResolutionError::SessionUnavailable);
        }

        let credentials = self.credentials.credentials_for_sender(message_sender)?;

        if credentials.process_id == 0 {
            return Err(IdentityResolutionError::ProcessExited);
        }

        let installed = self.applications.resolve_process(credentials, session_id)?;

        Ok(AuthenticatedApplication::from_verified_transport(
            installed.application_id,
            session_id.to_owned(),
            installed.declared_capabilities,
        ))
    }
}

fn is_valid_unique_sender(sender: &str) -> bool {
    sender.len() <= MAX_BUS_SENDER_BYTES
        && sender.starts_with(':')
        && sender.len() > 1
        && sender[1..].split('.').all(|part| {
            !part.is_empty()
                && part
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_')
        })
}

/// Kernel credentials obtained from an accepted Unix-domain socket.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UnixPeerCredentials {
    pub process_id: u32,
    pub user_id: u32,
    pub group_id: u32,
    /// Kernel procfs start-time value (clock ticks since boot), captured
    /// from a stable process snapshot before application/session resolution.
    pub process_start_time: u64,
}

/// Resolves the active AureaOS login session for a kernel-authenticated peer.
///
/// Implementations must verify that the PID still refers to the same process
/// instance, that its UID/GID match the supplied credentials, and that the
/// process belongs to exactly one active user session. pidfd plus process
/// start-time validation is recommended to close PID-reuse races.
pub trait UnixPeerSessionProvider: Send + Sync {
    fn session_for_peer(
        &self,
        credentials: UnixPeerCredentials,
    ) -> Result<String, IdentityResolutionError>;
}

/// Maps an authenticated Unix peer and session to trusted installed-app data.
///
/// Implementations must use package/launcher/scope metadata, never client
/// payload fields. Ambiguous or unowned processes must be rejected.
pub trait InstalledUnixApplicationResolver: Send + Sync {
    fn resolve_process(
        &self,
        credentials: UnixPeerCredentials,
        session_id: &str,
    ) -> Result<InstalledApplicationIdentity, IdentityResolutionError>;
}

/// Builds an authenticated application context directly from SO_PEERCRED data.
///
/// This resolver belongs inside the trusted service. Its input must be
/// obtained from the accepted socket by the transport, not decoded from IPC.
pub struct AuthenticatedUnixCallerResolver {
    sessions: Box<dyn UnixPeerSessionProvider>,
    applications: Box<dyn InstalledUnixApplicationResolver>,
}

impl AuthenticatedUnixCallerResolver {
    pub fn new(
        sessions: Box<dyn UnixPeerSessionProvider>,
        applications: Box<dyn InstalledUnixApplicationResolver>,
    ) -> Self {
        Self {
            sessions,
            applications,
        }
    }

    pub fn resolve(
        &self,
        credentials: UnixPeerCredentials,
    ) -> Result<AuthenticatedApplication, IdentityResolutionError> {
        if credentials.process_id == 0 || credentials.process_start_time == 0 {
            return Err(IdentityResolutionError::ProcessExited);
        }

        let session_id = self.sessions.session_for_peer(credentials)?;
        if session_id.is_empty()
            || session_id.len() > 128
            || session_id.chars().any(char::is_control)
        {
            return Err(IdentityResolutionError::SessionUnavailable);
        }

        let installed = self
            .applications
            .resolve_process(credentials, &session_id)?;

        Ok(AuthenticatedApplication::from_verified_transport(
            installed.application_id,
            session_id,
            installed.declared_capabilities,
        ))
    }
}
