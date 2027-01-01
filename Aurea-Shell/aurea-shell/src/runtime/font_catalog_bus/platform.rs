// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2026 Alessandro Ceccarelli

//! Strict OS-backed caller identity composition for the font catalog endpoint.

use std::sync::Arc;

use aurea_security::{
    ImageInstalledApplicationCatalog, LinuxInstalledUnixApplicationResolver,
    LinuxSessionBusCallerResolver, LogindUnixPeerSessionProvider, SessionBusCredentialProvider,
};

pub(crate) fn build_caller_resolver() -> Result<Arc<LinuxSessionBusCallerResolver>, String> {
    let credentials = SessionBusCredentialProvider::connect()
        .map_err(|error| format!("session bus credentials unavailable: {error:?}"))?;
    let sessions = LogindUnixPeerSessionProvider::connect()
        .map_err(|error| format!("logind session identity unavailable: {error:?}"))?;
    let catalog = ImageInstalledApplicationCatalog::open()
        .map_err(|error| format!("installed application catalog unavailable: {error}"))?;
    let applications = LinuxInstalledUnixApplicationResolver::new(Box::new(catalog));
    Ok(Arc::new(LinuxSessionBusCallerResolver::new(
        Box::new(credentials),
        Box::new(sessions),
        Box::new(applications),
    )))
}
