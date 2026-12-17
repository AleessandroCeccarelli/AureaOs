// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2026 Alessandro Ceccarelli

//! Production composition for the authenticated application Clipboard endpoint.
//!
//! This boundary deliberately requires the platform's trusted process/session
//! resolver and installed-application resolver. It never manufactures caller
//! identities from desktop entries, executable names or IPC payloads.

use std::{io, path::Path, sync::Arc};

use aurea_clipboard::{ClipboardIpcRuntime, ClipboardService};
use aurea_desktop_api::application::{
    AuthenticatedUnixCallerResolver, CapabilityPolicy, InstalledUnixApplicationResolver,
    PermissionBroker, PermissionBrokerAdministration, PermissionBrokerError, PermissionBrokerService, PermissionConsent,
    UnixPeerSessionProvider,
};
use aurea_security::{
    RandomPermissionGrantIdGenerator, StorageGrantRepository, SystemPermissionClock,
};
use aurea_storage::StorageBackend;

/// Owns the production Clipboard IPC listener and its authoritative permission broker.
pub struct ClipboardSecurityRuntime {
    ipc: ClipboardIpcRuntime,
    _permissions: Arc<dyn PermissionBroker>,
    administration: Arc<dyn PermissionBrokerAdministration>,
}

/// Errors while composing the trusted Clipboard runtime.
#[derive(Debug)]
pub enum ClipboardSecurityRuntimeError {
    GrantRepository(PermissionBrokerError),
    Ipc(io::Error),
}

impl std::fmt::Display for ClipboardSecurityRuntimeError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::GrantRepository(error) => {
                write!(formatter, "Clipboard permission storage unavailable: {error:?}")
            }
            Self::Ipc(error) => write!(formatter, "Clipboard IPC startup failed: {error}"),
        }
    }
}

impl std::error::Error for ClipboardSecurityRuntimeError {}

impl ClipboardSecurityRuntime {
    /// Starts the authenticated listener with durable grants and Shell consent.
    ///
    /// The session and application resolvers must be the platform's production
    /// trust adapters. Startup fails closed if grant storage or socket setup
    /// fails. The caller must pass a private, session-owned runtime socket path.
    pub fn start(
        socket_path: impl AsRef<Path>,
        service: Arc<ClipboardService>,
        storage: &dyn StorageBackend,
        sessions: Box<dyn UnixPeerSessionProvider>,
        applications: Box<dyn InstalledUnixApplicationResolver>,
        consent: Arc<dyn PermissionConsent>,
    ) -> Result<Self, ClipboardSecurityRuntimeError> {
        let repository = Arc::new(
            StorageGrantRepository::open(storage)
                .map_err(|_| ClipboardSecurityRuntimeError::GrantRepository(
                    PermissionBrokerError::StorageUnavailable,
                ))?,
        );
        let broker = Arc::new(PermissionBrokerService::new(
            CapabilityPolicy::new(),
            repository,
            Arc::new(SystemPermissionClock),
            Arc::new(RandomPermissionGrantIdGenerator),
            consent,
        ));
        let permissions: Arc<dyn PermissionBroker> = broker.clone();
        let administration: Arc<dyn PermissionBrokerAdministration> = broker;
        let resolver = Arc::new(AuthenticatedUnixCallerResolver::new(
            sessions,
            applications,
        ));
        let ipc = ClipboardIpcRuntime::start(
            socket_path,
            service,
            resolver,
            Arc::clone(&permissions),
        )
        .map_err(ClipboardSecurityRuntimeError::Ipc)?;

        Ok(Self {
            ipc,
            _permissions: permissions,
            administration,
        })
    }

    /// Returns the trusted administration handle for Shell-owned Settings only.
    pub fn permission_administration(&self) -> Arc<dyn PermissionBrokerAdministration> {
        Arc::clone(&self.administration)
    }

    /// Stops the listener and drains its accepted peer connections.
    pub fn shutdown(self) -> io::Result<()> {
        self.ipc.shutdown()
    }
}
