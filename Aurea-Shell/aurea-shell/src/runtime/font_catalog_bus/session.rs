// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2027 Alessandro Ceccarelli

//! Owns the single Desktop1 session-bus connection and its public interfaces.

use std::sync::Arc;

use aurea_desktop_api::{
    application::PermissionBroker,
    appearance::{AppearanceController, AppearanceProvider, typography::TypographyProvider},
    fonts::FontCatalogProvider,
};
use aurea_security::LinuxSessionBusCallerResolver;
use aurea_text_services::FontServices;
use zbus::blocking::connection::Builder;

use crate::{appearance::AppearanceManager, runtime::font_catalog::FontDescriptorPreparer};
use super::{
    interface::FontCatalogInterface,
    signals::DesktopSignalWorker,
};
use crate::runtime::appearance_bus::AppearanceInterface;
use crate::runtime::permission_bus::PermissionBusManager;
use crate::runtime::permission_bus::PermissionBusManager;

const BUS_NAME: &str = "org.aureaos.Desktop1";
const OBJECT_PATH: &str = "/org/aureaos/Desktop1";

/// Keeps both Desktop1 interfaces on one authenticated session-bus connection.
pub(crate) struct DesktopBusSession {
    connection: Option<zbus::blocking::Connection>,
    signals: Option<DesktopSignalWorker>,
}

impl DesktopBusSession {
    pub(crate) fn start(
        fonts: FontServices,
        preparer: Arc<FontDescriptorPreparer>,
        appearance: AppearanceController,
        manager: Arc<AppearanceManager>,
        resolver: Arc<LinuxSessionBusCallerResolver>,
        broker: Arc<dyn PermissionBroker>,
    ) -> Result<Self, String> {
        let font_provider: Arc<dyn FontCatalogProvider> = Arc::new(fonts);
        let font_changes = font_provider.subscribe();
        let typography_provider = manager.typography_provider();
        let appearance_changes = appearance.subscribe();
        let typography_changes = typography_provider.subscribe();

        let font_interface = FontCatalogInterface::new(
            Arc::clone(&font_provider), preparer, Arc::clone(&resolver), Arc::clone(&broker),
        );
        let permission_bus = PermissionBusManager::new(Arc::clone(&resolver), Arc::clone(&broker));
        let permission_interface = permission_bus.interface();
        let appearance_interface = AppearanceInterface::new(
            appearance.clone(), manager, resolver, broker,
        );

        let connection = Builder::session()
            .map_err(|error| format!("desktop session bus unavailable: {error}"))?
            .name(BUS_NAME)
            .map_err(|error| format!("desktop bus name rejected: {error}"))?
            .serve_at(OBJECT_PATH, font_interface)
            .map_err(|error| format!("FontCatalog1 interface rejected: {error}"))?
            .serve_at(OBJECT_PATH, appearance_interface)
            .map_err(|error| format!("Appearance1 interface rejected: {error}"))?
            .serve_at(OBJECT_PATH, permission_interface)
            .map_err(|error| format!("PermissionBroker1 interface rejected: {error}"))?
            .build()
            .map_err(|error| format!("desktop bus name unavailable: {error}"))?;

        let signals = DesktopSignalWorker::start(
            font_changes, appearance_changes, typography_changes,
            appearance, typography_provider, connection.clone(),
        )?;

        Ok(Self { connection: Some(connection), signals: Some(signals) })
    }
}

impl Drop for DesktopBusSession {
    fn drop(&mut self) {
        if let Some(mut signals) = self.signals.take() {
            signals.stop();
        }
        if let Some(connection) = self.connection.take() {
            let _ = connection.close();
        }
    }
}
