// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Font Catalog Client
// Copyright (C) 2026 Alessandro Ceccarelli

//! Font catalog client manager and transport adapters.

mod descriptor;
mod listener;
mod manager;
mod snapshot;
mod watch;

pub(crate) use listener::start_listener;
pub use manager::FontCatalogClient;
pub(crate) use manager::FontCatalogManager;

use aurea_desktop_api::fonts::FontCatalogError;

pub(crate) const BUS_NAME: &str = "org.aureaos.Desktop1";
pub(crate) const OBJECT_PATH: &str = "/org/aureaos/Desktop1";
pub(crate) const INTERFACE: &str = "org.aureaos.Desktop1.FontCatalog1";

pub(crate) fn map_error(error: &zbus::Error) -> FontCatalogError {
    match error {
        zbus::Error::MethodError(name, detail, _) => {
            let name = name.as_str();
            let detail = detail.as_deref().unwrap_or_default().to_ascii_lowercase();
            if name.ends_with(".LimitsExceeded") {
                FontCatalogError::ResourceLimit
            } else if name.ends_with(".UnknownObject") {
                FontCatalogError::FaceUnavailable
            } else if detail.contains("stale") {
                FontCatalogError::StaleGeneration
            } else if detail.contains("version") {
                FontCatalogError::IncompatibleVersion
            } else if name.ends_with(".InvalidArgs") {
                FontCatalogError::InvalidRequest
            } else {
                FontCatalogError::NotAvailable
            }
        }
        _ => FontCatalogError::NotAvailable,
    }
}

pub use snapshot::FontCatalogSnapshot;
pub use watch::FontCatalogWatch;
