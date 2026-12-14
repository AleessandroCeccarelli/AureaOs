// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Linux authenticated session-bus caller resolver
// Copyright (C) 2026 Alessandro Ceccarelli

//! Composes D-Bus peer credentials, kernel process identity, logind session
//! ownership and trusted installed-application attribution.
//!
//! This resolver is for trusted AureaOS services. It never accepts a UID,
//! PID, session ID or application ID from an application method payload.

use aurea_desktop_api::application::{
    AuthenticatedApplication, AuthenticatedUnixCallerResolver, BusCredentialProvider,
    IdentityResolutionError, InstalledUnixApplicationResolver, UnixPeerCredentials,
    UnixPeerSessionProvider,
};

use super::LinuxProcessIdentityResolver;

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
    /// The bus daemon supplies UID/PID. Procfs supplies effective GID and
    /// process start time, and the UID is cross-checked before the resulting
    /// kernel identity is passed to the existing logind/application resolver.
    pub fn resolve(
        &self,
        message_sender: &str,
    ) -> Result<AuthenticatedApplication, IdentityResolutionError> {
        let bus_peer = self
            .bus_credentials
            .credentials_for_sender(message_sender)?;

        if bus_peer.process_id == 0 {
            return Err(IdentityResolutionError::ProcessExited);
        }

        let process = self
            .processes
            .resolve(bus_peer.process_id)
            .map_err(|_| IdentityResolutionError::ProcessExited)?;

        // Re-query the same unique sender after procfs collection. If the
        // original bus connection disappeared while its PID was being
        // inspected, the daemon no longer resolves that sender. This closes
        // the disconnect/PID-reuse window between the first lookup and the
        // kernel snapshot; pidfd lifetime pinning remains separate hardening.
        let confirmed_peer = self
            .bus_credentials
            .credentials_for_sender(message_sender)?;
        if confirmed_peer != bus_peer
            || process.uid() != bus_peer.user_id
            || process.process_start_time() == 0
        {
            return Err(IdentityResolutionError::ProcessExited);
        }

        let kernel_peer = UnixPeerCredentials {
            process_id: bus_peer.process_id,
            user_id: process.uid(),
            group_id: process.gid(),
            process_start_time: process.process_start_time(),
        };

        self.unix_resolver.resolve(kernel_peer)
    }
}
