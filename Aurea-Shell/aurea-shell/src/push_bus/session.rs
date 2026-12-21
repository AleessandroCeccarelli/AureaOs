// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2026 Alessandro Ceccarelli

//! Owns the distributor bus name and wires the push system together.

use std::sync::Arc;

use aurea_push::{NtfyHttpTransport, PushManager, PushTransport, RegistrationStore};
use zbus::blocking::connection::Builder;

use super::delivery::BusDeliverySink;
use super::distributor::DistributorInterface;
use super::wire::{DISTRIBUTOR_BUS_NAME, DISTRIBUTOR_PATH};

/// Keeps the distributor registered while it is alive.
pub struct PushBusSession {
    manager: Arc<PushManager>,
    _connection: zbus::blocking::Connection,
}

impl PushBusSession {
    /// Starts on the user session bus with the stored server and registrations.
    pub fn start() -> Result<Self, String> {
        let store = RegistrationStore::from_environment()
            .ok_or_else(|| "no state directory for push registrations".to_owned())?;
        let builder =
            Builder::session().map_err(|error| format!("session bus unavailable: {error}"))?;
        Self::start_on(builder, store, Arc::new(NtfyHttpTransport))
    }

    /// Starts on a caller-supplied builder and transport (tests use fakes).
    pub fn start_on(
        builder: Builder<'static>,
        store: RegistrationStore,
        transport: Arc<dyn PushTransport>,
    ) -> Result<Self, String> {
        let sink = Arc::new(BusDeliverySink::default());
        let manager = Arc::new(PushManager::new(store, transport, sink.clone()));
        let connection = builder
            .name(DISTRIBUTOR_BUS_NAME)
            .map_err(|error| format!("push bus name rejected: {error}"))?
            .serve_at(
                DISTRIBUTOR_PATH,
                DistributorInterface {
                    manager: Arc::clone(&manager),
                },
            )
            .map_err(|error| format!("push interface rejected: {error}"))?
            .build()
            .map_err(|error| format!("push bus name unavailable: {error}"))?;
        sink.bind(connection.clone());
        manager.start();
        Ok(Self {
            manager,
            _connection: connection,
        })
    }

    /// For settings: the manager that owns registrations and the server.
    pub fn manager(&self) -> &Arc<PushManager> {
        &self.manager
    }
}
