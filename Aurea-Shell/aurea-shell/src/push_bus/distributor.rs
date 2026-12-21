// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2026 Alessandro Ceccarelli

//! The `org.unifiedpush.Distributor1` methods applications call.

use std::sync::Arc;

use aurea_push::{AppId, ConnectorToken, PushError, PushManager};
use zbus::fdo;
use zbus::message::Header;

use super::wire::{RESULT_FAILED, RESULT_REJECTED, RESULT_SUCCESS};

pub(super) struct DistributorInterface {
    pub(super) manager: Arc<PushManager>,
}

/// Maps a manager result to the protocol's `(result, reason)` pair.
pub(super) fn register_reply(
    manager: &PushManager,
    app: &str,
    token: &str,
    description: &str,
) -> (String, String) {
    let (Some(app), Some(token)) = (AppId::new(app), ConnectorToken::new(token)) else {
        return (
            RESULT_REJECTED.to_owned(),
            "invalid service or token".to_owned(),
        );
    };
    match manager.register(app, token, description) {
        Ok(outcome) => (RESULT_SUCCESS.to_owned(), outcome.endpoint.0),
        Err(PushError::TokenInUse | PushError::TooMany) => (
            RESULT_REJECTED.to_owned(),
            "registration refused".to_owned(),
        ),
        Err(PushError::Entropy(_)) => (RESULT_FAILED.to_owned(), "internal error".to_owned()),
    }
}

#[zbus::interface(name = "org.unifiedpush.Distributor1")]
impl DistributorInterface {
    /// `service` is the caller's own bus name; the endpoint comes back in the
    /// reason field on success, as well as through `NewEndpoint`.
    async fn register(
        &self,
        #[zbus(header)] header: Header<'_>,
        #[zbus(connection)] connection: &zbus::Connection,
        service: String,
        token: String,
        description: String,
    ) -> fdo::Result<(String, String)> {
        if !caller_owns(&header, connection, &service).await {
            return Ok((
                RESULT_REJECTED.to_owned(),
                "service is not yours".to_owned(),
            ));
        }
        Ok(register_reply(
            &self.manager,
            &service,
            &token,
            &description,
        ))
    }

    async fn unregister(
        &self,
        #[zbus(header)] header: Header<'_>,
        #[zbus(connection)] connection: &zbus::Connection,
        service: String,
        token: String,
    ) -> fdo::Result<()> {
        if !caller_owns(&header, connection, &service).await {
            return Err(fdo::Error::AccessDenied("service is not yours".to_owned()));
        }
        if let (Some(app), Some(token)) = (AppId::new(service), ConnectorToken::new(token)) {
            self.manager.unregister(&app, &token);
        }
        Ok(())
    }
}

/// An application may only act for the bus name it really owns.
async fn caller_owns(header: &Header<'_>, connection: &zbus::Connection, service: &str) -> bool {
    let Some(sender) = header.sender() else {
        return false;
    };
    let Ok(name) = zbus::names::BusName::try_from(service) else {
        return false;
    };
    let Ok(proxy) = fdo::DBusProxy::new(connection).await else {
        return false;
    };
    proxy
        .get_name_owner(name)
        .await
        .is_ok_and(|owner| owner.as_str() == sender.as_str())
}
