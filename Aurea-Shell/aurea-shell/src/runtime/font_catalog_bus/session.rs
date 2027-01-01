// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2026 Alessandro Ceccarelli

//! Owns the FontCatalog1 endpoint on the AureaOS user session bus.

use std::{
    sync::{Arc, mpsc::{self, Receiver, RecvTimeoutError, Sender}},
    thread::{self, JoinHandle},
    time::Duration,
};

use aurea_desktop_api::fonts::{FontCatalogChange, FontCatalogProvider};
use aurea_security::LinuxSessionBusCallerResolver;
use aurea_text_services::FontServices;
use zbus::blocking::connection::Builder;

use crate::runtime::font_catalog::FontDescriptorPreparer;

use super::interface::FontCatalogInterface;

const BUS_NAME: &str = "org.aureaos.Desktop1";
const OBJECT_PATH: &str = "/org/aureaos/Desktop1";
const SIGNAL_POLL_INTERVAL: Duration = Duration::from_millis(200);

/// Keeps the FontCatalog1 endpoint and its authenticated provider alive.
pub(crate) struct FontCatalogBusSession {
    connection: Option<zbus::blocking::Connection>,
    stop_signals: Sender<()>,
    signal_worker: Option<JoinHandle<()>>,
}

impl FontCatalogBusSession {
    pub(crate) fn start(
        fonts: FontServices,
        preparer: Arc<FontDescriptorPreparer>,
        resolver: Arc<LinuxSessionBusCallerResolver>,
    ) -> Result<Self, String> {
        let provider: Arc<dyn FontCatalogProvider> = Arc::new(fonts);
        let changes = provider.subscribe();
        let interface = FontCatalogInterface::new(Arc::clone(&provider), preparer, resolver);
        let builder = Builder::session()
            .map_err(|error| format!("font catalog session bus unavailable: {error}"))?;
        let connection = builder
            .name(BUS_NAME)
            .map_err(|error| format!("font catalog bus name rejected: {error}"))?
            .serve_at(OBJECT_PATH, interface)
            .map_err(|error| format!("font catalog interface rejected: {error}"))?
            .build()
            .map_err(|error| format!("font catalog bus name unavailable: {error}"))?;

        let (stop_signals, stopped) = mpsc::channel();
        let signal_connection = connection.clone();
        let signal_worker = thread::Builder::new()
            .name("aurea-font-catalog-signals".to_owned())
            .spawn(move || forward_changes(changes, stopped, signal_connection))
            .map_err(|error| format!("font catalog signal worker failed: {error}"))?;

        Ok(Self {
            connection: Some(connection),
            stop_signals,
            signal_worker: Some(signal_worker),
        })
    }
}

impl Drop for FontCatalogBusSession {
    fn drop(&mut self) {
        let _ = self.stop_signals.send(());
        if let Some(connection) = self.connection.take() {
            let _ = connection.close();
        }
        if let Some(worker) = self.signal_worker.take()
            && worker.join().is_err()
        {
            eprintln!("AureaOS: font catalog signal worker terminated unexpectedly");
        }
    }
}

fn forward_changes(
    changes: Receiver<FontCatalogChange>,
    stopped: Receiver<()>,
    connection: zbus::blocking::Connection,
) {
    loop {
        match stopped.try_recv() {
            Ok(()) | Err(mpsc::TryRecvError::Disconnected) => break,
            Err(mpsc::TryRecvError::Empty) => {}
        }
        let change = match changes.recv_timeout(SIGNAL_POLL_INTERVAL) {
            Ok(change) => change,
            Err(RecvTimeoutError::Timeout) => continue,
            Err(RecvTimeoutError::Disconnected) => break,
        };
        if let Err(error) = connection.emit_signal(
            None::<&str>,
            OBJECT_PATH,
            "org.aureaos.Desktop1.FontCatalog1",
            "CatalogChanged",
            &(change.generation.0, "catalog-replaced"),
        ) {
            eprintln!("AureaOS: font catalog invalidation signal failed: {error}");
        }
    }
}
