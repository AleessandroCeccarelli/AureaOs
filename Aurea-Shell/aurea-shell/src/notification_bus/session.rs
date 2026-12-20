// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2026 Alessandro Ceccarelli

//! Owns the `org.freedesktop.Notifications` name for the user session.

use std::sync::{Arc, Mutex};

use aurea_notifications::NotificationManager;
use zbus::blocking::connection::Builder;

use super::caller::NotificationCallerResolver;
use super::id_map::IdMap;
use super::interface::NotificationsInterface;
use super::signals::{OBJECT_PATH, forward_events};

const BUS_NAME: &str = "org.freedesktop.Notifications";

/// Keeps the service registered while it is alive.
pub struct NotificationBusSession {
    _connection: zbus::blocking::Connection,
}

impl NotificationBusSession {
    /// Starts on the user session bus. Fails when another notification daemon
    /// already owns the name rather than silently waiting behind it.
    pub fn start(
        manager: Arc<NotificationManager>,
        resolver: Arc<dyn NotificationCallerResolver>,
    ) -> Result<Self, String> {
        let builder =
            Builder::session().map_err(|error| format!("session bus unavailable: {error}"))?;
        Self::start_on(builder, manager, resolver)
    }

    /// Starts on a caller-supplied connection builder (tests use a private bus).
    pub fn start_on(
        builder: Builder<'static>,
        manager: Arc<NotificationManager>,
        resolver: Arc<dyn NotificationCallerResolver>,
    ) -> Result<Self, String> {
        let ids = Arc::new(Mutex::new(IdMap::default()));
        let events = manager.subscribe();
        let interface = NotificationsInterface {
            manager,
            resolver,
            ids: Arc::clone(&ids),
        };
        let connection = builder
            .name(BUS_NAME)
            .map_err(|error| format!("notification bus name rejected: {error}"))?
            .serve_at(OBJECT_PATH, interface)
            .map_err(|error| format!("notification interface rejected: {error}"))?
            .build()
            .map_err(|error| format!("notification bus name unavailable: {error}"))?;
        let signal_connection = connection.clone();
        std::thread::Builder::new()
            .name("aurea-notification-signals".to_owned())
            .spawn(move || forward_events(events, ids, signal_connection))
            .map_err(|error| format!("notification signal worker failed: {error}"))?;
        Ok(Self {
            _connection: connection,
        })
    }
}
