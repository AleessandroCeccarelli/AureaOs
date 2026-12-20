// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2026 Alessandro Ceccarelli

//! Builds the production caller resolver from the trusted system sources.

use std::sync::Arc;

use aurea_security::{
    ImageInstalledApplicationCatalog, LinuxInstalledUnixApplicationResolver,
    LinuxSessionBusCallerResolver, LogindUnixPeerSessionProvider, SessionBusCredentialProvider,
};

use super::caller::{NotificationCallerResolver, PlatformCallerResolver, UnverifiedCallerResolver};

/// D-Bus peer credentials, logind sessions and the installed-application
/// manifest. When any source is unavailable every caller is served as
/// unverified rather than the service refusing to start.
pub fn platform_caller_resolver() -> Arc<dyn NotificationCallerResolver> {
    match build() {
        Ok(resolver) => resolver,
        Err(reason) => {
            eprintln!(
                "AureaOS: notification callers cannot be verified ({reason}); serving them as unverified"
            );
            Arc::new(UnverifiedCallerResolver)
        }
    }
}

fn build() -> Result<Arc<dyn NotificationCallerResolver>, String> {
    let credentials = SessionBusCredentialProvider::connect()
        .map_err(|error| format!("session bus credentials: {error:?}"))?;
    let sessions =
        LogindUnixPeerSessionProvider::connect().map_err(|error| format!("logind: {error:?}"))?;
    let catalog = ImageInstalledApplicationCatalog::open()
        .map_err(|error| format!("application manifest: {error}"))?;
    let applications = LinuxInstalledUnixApplicationResolver::new(Box::new(catalog));
    let resolver = LinuxSessionBusCallerResolver::new(
        Box::new(credentials),
        Box::new(sessions),
        Box::new(applications),
    );
    Ok(PlatformCallerResolver::new(resolver))
}
