// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2027 Alessandro Ceccarelli

//! Authenticated application-facing PermissionBroker1 D-Bus adapter.
//!
//! The interface exposes only caller-owned grant operations. It never accepts
//! an application identity from the client and never exposes administration.

use std::sync::Arc;

use aurea_desktop_api::application::{
    wire, CapabilityRequest, PermissionBroker, PermissionGrantId,
};
use aurea_security::{LinuxSessionBusCallerResolver, ResolvedSessionBusCaller};
use zbus::{fdo, message::Header};

// Matches the authoritative durable repository's global grant ceiling.
const MAX_GRANTS_PER_RESPONSE: usize = 4096;

pub(crate) struct PermissionBrokerInterface {
    resolver: Arc<LinuxSessionBusCallerResolver>,
    broker: Arc<dyn PermissionBroker>,
}

impl PermissionBrokerInterface {
    pub(crate) fn new(
        resolver: Arc<LinuxSessionBusCallerResolver>,
        broker: Arc<dyn PermissionBroker>,
    ) -> Self {
        Self { resolver, broker }
    }

    fn authenticate(&self, header: &Header<'_>) -> fdo::Result<ResolvedSessionBusCaller> {
        let sender = header
            .sender()
            .map(|value| value.as_str().to_owned())
            .ok_or_else(|| fdo::Error::AccessDenied("missing D-Bus sender".to_owned()))?;
        if !is_unique_sender(&sender) {
            return Err(fdo::Error::AccessDenied("invalid D-Bus sender".to_owned()));
        }
        let caller = self
            .resolver
            .resolve_with_peer(&sender)
            .map_err(|_| fdo::Error::AccessDenied("caller identity could not be verified".to_owned()))?;
        caller
            .ensure_process_alive()
            .map_err(|_| fdo::Error::AccessDenied("caller process is no longer alive".to_owned()))?;
        Ok(caller)
    }
}

#[zbus::interface(name = "org.aureaos.PermissionBroker1")]
impl PermissionBrokerInterface {
    /// Requests one declared capability for the authenticated application.
    fn request_capability(
        &self,
        capability: String,
        scope: String,
        purpose: String,
        #[zbus(header)] header: Header<'_>,
    ) -> fdo::Result<String> {
        let caller = self.authenticate(&header)?;
        let capability = wire::capability_from_wire_id(&capability)
            .ok_or_else(|| fdo::Error::InvalidArgs("unknown capability identifier".to_owned()))?;
        let scope = wire::permission_scope_from_wire_id(&scope)
            .ok_or_else(|| fdo::Error::InvalidArgs("unknown permission scope".to_owned()))?;
        let request = CapabilityRequest { capability, scope, purpose };
        request
            .validate()
            .map_err(|_| fdo::Error::InvalidArgs("invalid permission purpose".to_owned()))?;
        let decision = self
            .broker
            .request_capability(caller.application(), request)
            .map_err(broker_error)?;
        caller
            .ensure_process_alive()
            .map_err(|_| fdo::Error::AccessDenied("caller process is no longer alive".to_owned()))?;
        Ok(wire::permission_decision_wire_id(decision).to_owned())
    }

    /// Lists only grants belonging to the authenticated application.
    fn list_own_grants(
        &self,
        #[zbus(header)] header: Header<'_>,
    ) -> fdo::Result<Vec<(String, String, String, String, u64, u64, u64)>> {
        let caller = self.authenticate(&header)?;
        let grants = self
            .broker
            .list_grants(caller.application())
            .map_err(broker_error)?;
        if grants.len() > MAX_GRANTS_PER_RESPONSE {
            return Err(fdo::Error::LimitsExceeded("grant inventory exceeds the bounded response limit".to_owned()));
        }
        caller
            .ensure_process_alive()
            .map_err(|_| fdo::Error::AccessDenied("caller process is no longer alive".to_owned()))?;
        Ok(grants
            .into_iter()
            .map(|grant| {
                (
                    grant.id.as_u128().to_string(),
                    wire::capability_wire_id(grant.capability).to_owned(),
                    wire::permission_scope_wire_id(grant.scope).to_owned(),
                    grant.session_id.unwrap_or_default(),
                    grant.created_unix_seconds,
                    grant.expires_unix_seconds.unwrap_or_default(),
                    grant.revoked_unix_seconds.unwrap_or_default(),
                )
            })
            .collect())
    }

    /// Revokes a grant only after the broker verifies its ownership.
    fn revoke_grant(
        &self,
        grant_id_decimal: String,
        #[zbus(header)] header: Header<'_>,
    ) -> fdo::Result<bool> {
        let caller = self.authenticate(&header)?;
        let grant_id = PermissionGrantId::from_wire_decimal(&grant_id_decimal)
            .ok_or_else(|| fdo::Error::InvalidArgs("invalid grant identifier".to_owned()))?;
        self.broker
            .revoke_grant(caller.application(), grant_id)
            .map_err(broker_error)?;
        caller
            .ensure_process_alive()
            .map_err(|_| fdo::Error::AccessDenied("caller process is no longer alive".to_owned()))?;
        Ok(true)
    }
}

fn broker_error(error: aurea_desktop_api::application::PermissionBrokerError) -> fdo::Error {
    use aurea_desktop_api::application::PermissionBrokerError as Error;
    match error {
        Error::InvalidRequest => fdo::Error::InvalidArgs("invalid permission request".to_owned()),
        Error::IdentityUnavailable | Error::PermissionDenied | Error::GrantNotFound => {
            fdo::Error::AccessDenied("permission operation denied".to_owned())
        }
        Error::PolicyUnavailable | Error::StorageUnavailable => {
            fdo::Error::Failed("permission broker unavailable".to_owned())
        }
    }
}

fn is_unique_sender(sender: &str) -> bool {
    sender.len() <= 255
        && sender.starts_with(':')
        && sender.len() > 1
        && sender[1..].split('.').all(|part| {
            !part.is_empty()
                && part
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_')
        })
}
