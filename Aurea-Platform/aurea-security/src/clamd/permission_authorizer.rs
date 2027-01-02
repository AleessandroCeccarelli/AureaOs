// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Shield application permission adapter
// Copyright (C) 2026 Alessandro Ceccarelli

//! Operation-time bridge from kernel-authenticated Unix peers to the
//! application permission broker.
//!
//! The resolver is a trusted platform integration point. It must bind the
//! exact SO_PEERCRED PID/UID/GID tuple to one installed application and active
//! user session, defend against PID reuse, and fail closed on ambiguity.

use std::io;

use aurea_desktop_api::application::{
    ApplicationCapability, AuthenticatedApplication, AuthenticatedUnixCallerResolver,
    PermissionBroker, UnixPeerCredentials,
};

use super::{ScanAuthorizer, ScanPeerIdentity};
use crate::LinuxProcessIdentityResolver;

/// Resolves kernel-authenticated Unix peer credentials to installed app identity.
///
/// Implementations must not accept identity, application IDs, session IDs or
/// capabilities from the IPC payload. They should validate process lifetime,
/// UID/session ownership and unambiguous installed-app attribution.
pub trait ScanPeerApplicationResolver: Send + Sync {
    fn resolve(&self, peer: ScanPeerIdentity) -> io::Result<AuthenticatedApplication>;
}

/// Enforces the live AureaOS SecurityScan grant at the private Shield boundary.
///
/// Both descriptor registration and every scan submission re-resolve the
/// peer and query authoritative grant storage. No grant decision is cached.
pub struct PermissionBrokerScanAuthorizer {
    resolver: Box<dyn ScanPeerApplicationResolver>,
    permissions: std::sync::Arc<dyn PermissionBroker>,
}

impl PermissionBrokerScanAuthorizer {
    pub fn new(
        resolver: Box<dyn ScanPeerApplicationResolver>,
        permissions: std::sync::Arc<dyn PermissionBroker>,
    ) -> Self {
        Self {
            resolver,
            permissions,
        }
    }

    fn require_scan_grant(&self, peer: ScanPeerIdentity) -> io::Result<()> {
        peer.ensure_alive()?;
        let caller = self.resolver.resolve(peer.clone())?;
        peer.ensure_alive()?;
        if !caller.declares(ApplicationCapability::SecurityScan) {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "installed application has not declared SecurityScan",
            ));
        }

        match self
            .permissions
            .has_active_grant(&caller, ApplicationCapability::SecurityScan)
        {
            Ok(true) => peer.ensure_alive(),
            Ok(false) => Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "application has no active SecurityScan grant",
            )),
            Err(_) => Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "SecurityScan authorization is unavailable",
            )),
        }
    }
}

impl ScanAuthorizer for PermissionBrokerScanAuthorizer {
    fn authorize_peer(&self, peer: ScanPeerIdentity) -> io::Result<()> {
        self.require_scan_grant(peer)
    }

    fn authorize(
        &self,
        peer: ScanPeerIdentity,
        _request: &aurea_desktop_api::security::ScanRequest,
    ) -> io::Result<()> {
        // Re-check at operation time; registration authorization is not reusable.
        self.require_scan_grant(peer)
    }
}

/// Production adapter from socket-derived SO_PEERCRED values to the API's
/// trusted Unix caller resolver. The injected resolver must use OS session,
/// process-instance and installed-package metadata; this adapter deliberately
/// has no client-controlled identity inputs.
pub struct UnixPeerScanApplicationResolver {
    resolver: AuthenticatedUnixCallerResolver,
}

impl UnixPeerScanApplicationResolver {
    pub fn new(resolver: AuthenticatedUnixCallerResolver) -> Self {
        Self { resolver }
    }

    /// Opens the trusted AureaOS image application catalog and logind session
    /// resolver used for first-party native applications.
    ///
    /// Applications not represented by the protected image manifest are
    /// rejected. RPM/Flatpak attribution must be added through an explicitly
    /// trusted composite catalog before those deployments can use Shield.
    pub fn open_image_catalog() -> io::Result<Self> {
        use crate::{
            ImageInstalledApplicationCatalog, LinuxInstalledUnixApplicationResolver,
            LogindUnixPeerSessionProvider,
        };

        let sessions = LogindUnixPeerSessionProvider::connect().map_err(|error| {
            io::Error::other(format!("logind session provider unavailable: {error:?}"))
        })?;
        let catalog = ImageInstalledApplicationCatalog::open().map_err(|error| {
            io::Error::other(format!("AureaOS image application catalog unavailable: {error}"))
        })?;
        let applications = LinuxInstalledUnixApplicationResolver::new(Box::new(catalog));
        let resolver = AuthenticatedUnixCallerResolver::new(
            Box::new(sessions),
            Box::new(applications),
        );
        Ok(Self::new(resolver))
    }
}

impl ScanPeerApplicationResolver for UnixPeerScanApplicationResolver {
    fn resolve(&self, peer: ScanPeerIdentity) -> io::Result<AuthenticatedApplication> {
        let process_id = u32::try_from(peer.pid()).map_err(|_| {
            io::Error::new(io::ErrorKind::PermissionDenied, "invalid Unix peer PID")
        })?;
        let current = LinuxProcessIdentityResolver::new()
            .resolve(process_id)
            .map_err(|_| {
                io::Error::new(
                    io::ErrorKind::PermissionDenied,
                    "Unix peer process identity could not be verified",
                )
            })?;
        if current.uid() != peer.uid()
            || current.gid() != peer.gid()
            || current.process_start_time() != peer.process_start_time()
        {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "Unix peer process instance changed after connection acceptance",
            ));
        }
        self.resolver
            .resolve(UnixPeerCredentials {
                process_id,
                user_id: peer.uid(),
                group_id: peer.gid(),
                process_start_time: peer.process_start_time(),
            })
            .map_err(|_| {
                io::Error::new(
                    io::ErrorKind::PermissionDenied,
                    "Unix peer application identity could not be authenticated",
                )
            })
    }
}
