// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2026 Alessandro Ceccarelli

//! Builds the fail-closed notification caller authorizer from trusted sources.

use std::sync::Arc;

use aurea_desktop_api::application::PermissionBroker;
use aurea_security::{
    ImageInstalledApplicationCatalog, LinuxInstalledUnixApplicationResolver,
    LinuxSessionBusCallerResolver, LogindUnixPeerSessionProvider, SessionBusCredentialProvider,
};

use super::caller::{NotificationCallerResolver, PlatformCallerResolver};

/// Creates the production notification authorizer. Failure is propagated:
/// an unverified shared producer identity is never used as an authorization fallback.
pub fn platform_caller_resolver(
    broker: Arc<dyn PermissionBroker>,
) -> Result<Arc<dyn NotificationCallerResolver>, String> {
    let credentials = SessionBusCredentialProvider::connect()
        .map_err(|error| format!("session bus credentials: {error:?}"))?;
    let sessions = LogindUnixPeerSessionProvider::connect()
        .map_err(|error| format!("logind: {error:?}"))?;
    let catalog = ImageInstalledApplicationCatalog::open()
        .map_err(|error| format!("application manifest: {error}"))?;
    let applications = LinuxInstalledUnixApplicationResolver::new(Box::new(catalog));
    let resolver = LinuxSessionBusCallerResolver::new(
        Box::new(credentials),
        Box::new(sessions),
        Box::new(applications),
    );
    Ok(PlatformCallerResolver::new(resolver, broker))
}
