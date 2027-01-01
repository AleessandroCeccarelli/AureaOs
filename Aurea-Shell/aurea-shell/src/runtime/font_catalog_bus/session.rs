// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2026 Alessandro Ceccarelli

//! Owns the single Desktop1 session-bus connection and its public interfaces.

use std::{
    sync::{Arc, mpsc::{self, Receiver, RecvTimeoutError, Sender}},
    thread::{self, JoinHandle},
    time::Duration,
};

use aurea_desktop_api::{
    application::PermissionBroker,
    appearance::{AppearanceController, AppearanceProvider, typography::TypographyProvider, wire::{
        color_scheme_wire_id, font_family_preference_kind_wire_id, form_profile_wire_id,
        palette_wire_id, theme_preference_wire_id,
    }},
    fonts::{FontCatalogChange, FontCatalogProvider},
};
use aurea_security::LinuxSessionBusCallerResolver;
use aurea_text_services::FontServices;
use zbus::blocking::connection::Builder;

use crate::{appearance::AppearanceManager, runtime::font_catalog::FontDescriptorPreparer};

use super::interface::FontCatalogInterface;
use crate::runtime::appearance_bus::AppearanceInterface;

const BUS_NAME: &str = "org.aureaos.Desktop1";
const OBJECT_PATH: &str = "/org/aureaos/Desktop1";
const SIGNAL_POLL_INTERVAL: Duration = Duration::from_millis(200);

/// Keeps both Desktop1 interfaces on one authenticated session-bus connection.
pub(crate) struct DesktopBusSession {
    connection: Option<zbus::blocking::Connection>,
    stop_signals: Sender<()>,
    signal_worker: Option<JoinHandle<()>>,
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
        // Apply the persisted theme before subscribers and the first D-Bus snapshot exist.
        manager.initialize_appearance(&appearance);

        let font_provider: Arc<dyn FontCatalogProvider> = Arc::new(fonts);
        let font_changes = font_provider.subscribe();
        let typography_provider = manager.typography_provider();
        let appearance_changes = appearance.subscribe();
        let typography_changes = typography_provider.subscribe();

        let font_interface = FontCatalogInterface::new(
            Arc::clone(&font_provider), preparer, Arc::clone(&resolver), Arc::clone(&broker),
        );
        let appearance_interface = AppearanceInterface::new(
            appearance.clone(), manager, resolver, broker,
        );

        let builder = Builder::session()
            .map_err(|error| format!("desktop session bus unavailable: {error}"))?;
        let connection = builder
            .name(BUS_NAME)
            .map_err(|error| format!("desktop bus name rejected: {error}"))?
            .serve_at(OBJECT_PATH, font_interface)
            .map_err(|error| format!("FontCatalog1 interface rejected: {error}"))?
            .serve_at(OBJECT_PATH, appearance_interface)
            .map_err(|error| format!("Appearance1 interface rejected: {error}"))?
            .build()
            .map_err(|error| format!("desktop bus name unavailable: {error}"))?;

        let (stop_signals, stopped) = mpsc::channel();
        let signal_connection = connection.clone();
        let signal_worker = thread::Builder::new()
            .name("aurea-desktop-signals".to_owned())
            .spawn(move || {
                forward_changes(
                    font_changes, appearance_changes, typography_changes,
                    appearance, typography_provider, stopped, signal_connection,
                )
            })
            .map_err(|error| format!("desktop signal worker failed: {error}"))?;

        Ok(Self {
            connection: Some(connection),
            stop_signals,
            signal_worker: Some(signal_worker),
        })
    }
}

impl Drop for DesktopBusSession {
    fn drop(&mut self) {
        let _ = self.stop_signals.send(());
        if let Some(connection) = self.connection.take() {
            let _ = connection.close();
        }
        if let Some(worker) = self.signal_worker.take()
            && worker.join().is_err()
        {
            eprintln!("AureaOS: desktop signal worker terminated unexpectedly");
        }
    }
}

fn forward_changes(
    font_changes: Receiver<FontCatalogChange>,
    appearance_changes: Receiver<aurea_desktop_api::appearance::AppearanceSnapshot>,
    typography_changes: Receiver<aurea_desktop_api::appearance::typography::TypographySnapshot>,
    appearance: AppearanceController,
    typography_provider: Arc<dyn TypographyProvider>,
    stopped: Receiver<()>,
    connection: zbus::blocking::Connection,
) {
    loop {
        match stopped.try_recv() {
            Ok(()) | Err(mpsc::TryRecvError::Disconnected) => break,
            Err(mpsc::TryRecvError::Empty) => {}
        }

        for change in font_changes.try_iter() {
            if let Err(error) = connection.emit_signal(
                None::<&str>, OBJECT_PATH, "org.aureaos.Desktop1.FontCatalog1",
                "CatalogChanged", &(change.generation.0, "catalog-replaced"),
            ) {
                eprintln!("AureaOS: font catalog invalidation signal failed: {error}");
            }
        }

        let appearance_changed = appearance_changes.try_iter().last().is_some();
        let typography_changed = typography_changes.try_iter().last().is_some();
        if appearance_changed || typography_changed {
            // The interfaces publish the latest combined state, not intermediate
            // values that may have been coalesced during one dispatch interval.
            let visual = appearance.snapshot();
            let typography = typography_provider.snapshot();
            let payload = (
                theme_preference_wire_id(visual.preference),
                color_scheme_wire_id(visual.color_scheme),
                palette_wire_id(visual.palette),
                form_profile_wire_id(visual.form),
                visual.reduced_motion,
                visual.reduced_transparency,
                visual.high_contrast,
                font_family_preference_kind_wire_id(&typography.preference),
                typography.family_name,
                typography.generation,
            );
            if let Err(error) = connection.emit_signal(
                None::<&str>, OBJECT_PATH, "org.aureaos.Desktop1.Appearance1",
                "AppearanceChanged", &payload,
            ) {
                eprintln!("AureaOS: appearance change signal failed: {error}");
            }
        }

        match stopped.recv_timeout(SIGNAL_POLL_INTERVAL) {
            Ok(()) | Err(RecvTimeoutError::Disconnected) => break,
            Err(RecvTimeoutError::Timeout) => {}
        }
    }
}

