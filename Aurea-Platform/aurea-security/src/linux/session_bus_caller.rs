// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Linux authenticated session-bus caller resolver
// Copyright (C) 2026 Alessandro Ceccarelli

//! Composes D-Bus peer credentials, kernel process identity, logind session
//! ownership and trusted installed-application attribution.
//!
//! This resolver is for trusted AureaOS services. It never accepts a UID,
//! PID, session ID or application ID from an application method payload.

use std::os::fd::OwnedFd;

use aurea_desktop_api::application::{
    AuthenticatedApplication, AuthenticatedUnixCallerResolver, BusCredentialProvider,
    IdentityResolutionError, InstalledUnixApplicationResolver, UnixPeerCredentials,
    UnixPeerSessionProvider,
};

use super::process_identity::ensure_pidfd_alive;
use super::LinuxProcessIdentityResolver;

/// Verified result for one live D-Bus sender process instance.
///
/// Fields are private so callers cannot manufacture or alter the authenticated
/// application/process association. The pidfd remains owned by this value
/// while a trusted service performs its exact Wayland/D-Bus peer comparison.
pub struct ResolvedSessionBusCaller {
    application: AuthenticatedApplication,
    peer: UnixPeerCredentials,
    process_handle: OwnedFd,
}

impl ResolvedSessionBusCaller {
    /// Returns the application identity resolved from trusted OS metadata.
    pub fn application(&self) -> &AuthenticatedApplication {
        &self.application
    }

    /// Returns the complete process-instance identity captured by the resolver.
    pub fn peer_credentials(&self) -> UnixPeerCredentials {
        self.peer
    }

    /// Confirms that the exact process instance pinned during resolution is alive.
    pub fn ensure_process_alive(&self) -> Result<(), IdentityResolutionError> {
        ensure_pidfd_alive(&self.process_handle)
            .map_err(|_| IdentityResolutionError::ProcessExited)
    }

    /// Confirms that a currently pinned Wayland peer describes this exact
    /// D-Bus sender process instance. The caller must obtain the Wayland tuple
    /// from the compositor's live server-side client registry, never IPC data.
    ///
    /// All four fields, including kernel process start time, must match. The
    /// D-Bus pidfd is checked immediately before comparison; the compositor
    /// must independently keep its Wayland pidfd pinned and revalidate it when
    /// using the association.
    pub fn matches_wayland_peer(
        &self,
        wayland_peer: UnixPeerCredentials,
    ) -> Result<bool, IdentityResolutionError> {
        self.ensure_process_alive()?;
        Ok(self.peer == wayland_peer)
    }

    /// Consumes the verified result and returns its application identity.
    fn into_application(self) -> AuthenticatedApplication {
        self.application
    }
}

/// Binds one unique D-Bus sender to a verified installed AureaOS application.
pub struct LinuxSessionBusCallerResolver {
    bus_credentials: Box<dyn BusCredentialProvider>,
    processes: LinuxProcessIdentityResolver,
    unix_resolver: AuthenticatedUnixCallerResolver,
}

impl LinuxSessionBusCallerResolver {
    /// Creates a resolver from trusted platform adapters.
    ///
    /// The supplied providers must be constructed inside the service process.
    /// The application resolver must use an authoritative package catalog and
    /// fail closed when package provenance or manifest ownership is unclear.
    pub fn new(
        bus_credentials: Box<dyn BusCredentialProvider>,
        sessions: Box<dyn UnixPeerSessionProvider>,
        applications: Box<dyn InstalledUnixApplicationResolver>,
    ) -> Self {
        Self {
            bus_credentials,
            processes: LinuxProcessIdentityResolver::new(),
            unix_resolver: AuthenticatedUnixCallerResolver::new(sessions, applications),
        }
    }

    /// Resolves the sender taken from the received D-Bus message header.
    ///
    /// This compatibility method returns only the authenticated application.
    /// Trusted cross-transport adapters should use `resolve_with_peer`.
    pub fn resolve(
        &self,
        message_sender: &str,
    ) -> Result<AuthenticatedApplication, IdentityResolutionError> {
        self.resolve_with_peer(message_sender)
            .map(ResolvedSessionBusCaller::into_application)
    }

    /// Resolves a unique D-Bus sender and retains its verified process identity.
    ///
    /// The bus daemon supplies UID/PID. Procfs supplies effective GID and
    /// process start time. A pidfd pins that exact process instance until the
    /// returned result is dropped. The same unique sender is re-queried after
    /// application/session resolution, and the pinned process is checked again.
    pub fn resolve_with_peer(
        &self,
        message_sender: &str,
    ) -> Result<ResolvedSessionBusCaller, IdentityResolutionError> {
        let bus_peer = self
            .bus_credentials
            .credentials_for_sender(message_sender)?;

        if bus_peer.process_id == 0 {
            return Err(IdentityResolutionError::ProcessExited);
        }

        let (process, process_handle) = self
            .processes
            .resolve_pinned(bus_peer.process_id)
            .map_err(|_| IdentityResolutionError::ProcessExited)?;

        if process.uid() != bus_peer.user_id || process.process_start_time() == 0 {
            return Err(IdentityResolutionError::ProcessExited);
        }

        let kernel_peer = UnixPeerCredentials {
            process_id: bus_peer.process_id,
            user_id: process.uid(),
            group_id: process.gid(),
            process_start_time: process.process_start_time(),
        };

        // The existing resolver verifies session ownership and installed
        // application attribution against this complete kernel identity.
        let application = self.unix_resolver.resolve(kernel_peer)?;

        // Re-query the same unique sender after potentially expensive
        // attribution. A vanished/replaced connection fails closed.
        let confirmed_peer = self
            .bus_credentials
            .credentials_for_sender(message_sender)?;
        if confirmed_peer != bus_peer {
            return Err(IdentityResolutionError::ProcessExited);
        }
        ensure_pidfd_alive(&process_handle)
            .map_err(|_| IdentityResolutionError::ProcessExited)?;

        Ok(ResolvedSessionBusCaller {
            application,
            peer: kernel_peer,
            process_handle,
        })
    }
}
