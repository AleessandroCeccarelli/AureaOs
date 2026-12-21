// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2026 Alessandro Ceccarelli

//! Calls applications back over the bus.
//!
//! Calls are fire-and-forget: an application that is not running is started
//! by bus activation, and a slow one must never stall the push stream.

use std::sync::OnceLock;

use aurea_push::{AppId, ConnectorToken, DeliverySink, Endpoint, PushMessage};
use zbus::blocking::Connection;
use zbus::message::{Flags, Message};

use super::wire::{CONNECTOR_INTERFACE, CONNECTOR_MESSAGE, CONNECTOR_NEW_ENDPOINT, CONNECTOR_PATH};

/// Sink bound to the bus connection once the session has built it.
#[derive(Default)]
pub struct BusDeliverySink {
    connection: OnceLock<Connection>,
}

impl BusDeliverySink {
    pub(super) fn bind(&self, connection: Connection) {
        let _ = self.connection.set(connection);
    }

    fn send(
        &self,
        app: &AppId,
        member: &str,
        finish: impl FnOnce(zbus::message::Builder<'_>) -> zbus::Result<Message>,
    ) {
        let Some(connection) = self.connection.get() else {
            return;
        };
        let built = Message::method_call(CONNECTOR_PATH, member)
            .and_then(|builder| builder.destination(app.as_str()))
            .and_then(|builder| builder.interface(CONNECTOR_INTERFACE))
            .and_then(|builder| builder.with_flags(Flags::NoReplyExpected))
            .and_then(finish);
        if let Ok(message) = built {
            let _ = connection.send(&message);
        }
    }
}

impl DeliverySink for BusDeliverySink {
    fn deliver(&self, app: &AppId, message: PushMessage) {
        self.send(app, CONNECTOR_MESSAGE, |builder| {
            builder.build(&(
                message.token.as_str(),
                message.payload.as_slice(),
                message.id.as_str(),
            ))
        });
    }

    fn endpoint_ready(&self, app: &AppId, token: &ConnectorToken, endpoint: &Endpoint) {
        self.send(app, CONNECTOR_NEW_ENDPOINT, |builder| {
            builder.build(&(token.as_str(), endpoint.0.as_str()))
        });
    }
}
