// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2026 Alessandro Ceccarelli

//! Owns the FontCatalog1 endpoint on the AureaOS user session bus.

use std::sync::Arc;

use aurea_desktop_api::fonts::FontCatalogProvider;
use aurea_security::LinuxSessionBusCallerResolver;
use aurea_text_services::FontServices;
use zbus::blocking::connection::Builder;

use crate::runtime::font_catalog::FontDescriptorPreparer;

use super::interface::FontCatalogInterface;

const BUS_NAME: &str = "org.aureaos.Desktop1";
const OBJECT_PATH: &str = "/org/aureaos/Desktop1";

/// Keeps the FontCatalog1 endpoint and its authenticated provider alive.
pub(crate) struct FontCatalogBusSession {
    _connection: zbus::blocking::Connection,
}

impl FontCatalogBusSession {
    pub(crate) fn start(
        fonts: FontServices,
        preparer: Arc<FontDescriptorPreparer>,
        resolver: Arc<LinuxSessionBusCallerResolver>,
    ) -> Result<Self, String> {
        let provider: Arc<dyn FontCatalogProvider> = Arc::new(fonts);
        let interface = FontCatalogInterface::new(provider, preparer, resolver);
        let builder = Builder::session()
            .map_err(|error| format!("font catalog session bus unavailable: {error}"))?;
        let connection = builder
            .name(BUS_NAME)
            .map_err(|error| format!("font catalog bus name rejected: {error}"))?
            .serve_at(OBJECT_PATH, interface)
            .map_err(|error| format!("font catalog interface rejected: {error}"))?
            .build()
            .map_err(|error| format!("font catalog bus name unavailable: {error}"))?;
        Ok(Self {
            _connection: connection,
        })
    }
}
