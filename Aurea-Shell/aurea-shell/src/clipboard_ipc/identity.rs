// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2026 Alessandro Ceccarelli

//! Resolves which installed application owns a connecting process.

use std::sync::Arc;

use aurea_desktop_api::application::AuthenticatedUnixCallerResolver;
use aurea_security::{
    ImageInstalledApplicationCatalog, LinuxInstalledUnixApplicationResolver,
    LogindUnixPeerSessionProvider,
};

/// Builds the resolver from the trusted system sources: logind for the login
/// session and the protected application manifest of the installed image.
pub(super) fn caller_resolver() -> Result<Arc<AuthenticatedUnixCallerResolver>, String> {
    let sessions = LogindUnixPeerSessionProvider::connect()
        .map_err(|error| format!("logind session provider unavailable: {error:?}"))?;
    let catalog = ImageInstalledApplicationCatalog::open()
        .map_err(|error| format!("installed application manifest unavailable: {error}"))?;
    let applications = LinuxInstalledUnixApplicationResolver::new(Box::new(catalog));
    Ok(Arc::new(AuthenticatedUnixCallerResolver::new(
        Box::new(sessions),
        Box::new(applications),
    )))
}
