// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Permission Client
// Copyright (C) 2027 Alessandro Ceccarelli

//! Coordinates the shared PermissionBroker1 transport and typed API mapping.

use std::{sync::Mutex, time::Duration};

use aurea_desktop_api::application::{
    ApplicationCapability, PermissionDecision, PermissionScope, wire,
};
use zbus::blocking::{Connection, connection::Builder};

const BUS_NAME: &str = "org.aureaos.Desktop1";
const OBJECT_PATH: &str = "/org/aureaos/Desktop1";
const INTERFACE: &str = "org.aureaos.PermissionBroker1";

/// Default upper bound for a user-mediated permission request.
///
/// The Shell consent queue currently waits up to 120 seconds. The client
/// leaves a small transport margin so a normal user decision is not cut off
/// by zbus' much shorter default method-call timeout.
pub const DEFAULT_CONSENT_CALL_TIMEOUT: Duration = Duration::from_secs(135);

/// Errors returned by the PermissionBroker1 client.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PermissionClientError {
    BusUnavailable,
    TransportFailure,
    InvalidRequest,
    InvalidResponse,
    PermissionDenied,
    ServiceUnavailable,
}

/// Caller-owned grant information returned by PermissionBroker1.
///
/// No application ID is included: the service scopes this list to the
/// authenticated D-Bus peer and deliberately does not echo caller identity.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PermissionClientGrant {
    pub id: u128,
    pub capability: ApplicationCapability,
    pub scope: PermissionScope,
    pub session_id: Option<String>,
    pub created_unix_seconds: u64,
    pub expires_unix_seconds: Option<u64>,
    pub revoked_unix_seconds: Option<u64>,
}

/// One reusable client connection for an application process.
pub struct PermissionClient {
    connection: Mutex<Connection>,
}

impl PermissionClient {
    /// Connects to the current user's AureaOS desktop session.
    pub fn session() -> Result<Self, PermissionClientError> {
        Self::with_timeout(DEFAULT_CONSENT_CALL_TIMEOUT)
    }

    /// Connects with an explicit method-call timeout.
    ///
    /// The timeout must exceed the Shell consent response timeout if the
    /// application expects to wait for an interactive user decision.
    pub fn with_timeout(timeout: Duration) -> Result<Self, PermissionClientError> {
        if timeout.is_zero() {
            return Err(PermissionClientError::InvalidRequest);
        }
        let connection = Builder::session()
            .map_err(|_| PermissionClientError::BusUnavailable)?
            .method_timeout(timeout)
            .build()
            .map_err(|_| PermissionClientError::BusUnavailable)?;
        Ok(Self {
            connection: Mutex::new(connection),
        })
    }

    /// Requests one capability. Caller identity is always derived by the
    /// service from the D-Bus peer and cannot be supplied by this API.
    pub fn request_capability(
        &self,
        capability: ApplicationCapability,
        scope: PermissionScope,
        purpose: &str,
    ) -> Result<PermissionDecision, PermissionClientError> {
        if purpose.trim().is_empty()
            || purpose.len() > aurea_desktop_api::application::MAX_PERMISSION_PURPOSE_BYTES
            || purpose.chars().any(char::is_control)
        {
            return Err(PermissionClientError::InvalidRequest);
        }
        let connection = self.connection.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let message = connection.call_method(
            Some(BUS_NAME),
            OBJECT_PATH,
            Some(INTERFACE),
            "RequestCapability",
            &(
                wire::capability_wire_id(capability),
                wire::permission_scope_wire_id(scope),
                purpose,
            ),
        ).map_err(map_transport_error)?;
        let decision: String = message.body().deserialize()
            .map_err(|_| PermissionClientError::InvalidResponse)?;
        wire::permission_decision_from_wire_id(&decision)
            .ok_or(PermissionClientError::InvalidResponse)
    }

    /// Lists only grants owned by the authenticated application peer.
    pub fn list_own_grants(&self) -> Result<Vec<PermissionClientGrant>, PermissionClientError> {
        let connection = self.connection.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let message = connection.call_method(
            Some(BUS_NAME), OBJECT_PATH, Some(INTERFACE), "ListOwnGrants", &(),
        ).map_err(map_transport_error)?;
        let records: Vec<(String, String, String, String, u64, u64, u64)> =
            message.body().deserialize().map_err(|_| PermissionClientError::InvalidResponse)?;
        if records.len() > 4096 {
            return Err(PermissionClientError::InvalidResponse);
        }
        records.into_iter().map(|record| {
            let id = aurea_desktop_api::application::PermissionGrantId::from_wire_decimal(&record.0)
                .ok_or(PermissionClientError::InvalidResponse)?
                .as_u128();
            let capability = wire::capability_from_wire_id(&record.1)
                .ok_or(PermissionClientError::InvalidResponse)?;
            let scope = wire::permission_scope_from_wire_id(&record.2)
                .ok_or(PermissionClientError::InvalidResponse)?;
            let session_id = match scope {
                PermissionScope::Session if !record.3.is_empty() => Some(record.3),
                PermissionScope::Persistent if record.3.is_empty() => None,
                _ => return Err(PermissionClientError::InvalidResponse),
            };
            Ok(PermissionClientGrant {
                id,
                capability,
                scope,
                session_id,
                created_unix_seconds: record.4,
                expires_unix_seconds: (record.5 != 0).then_some(record.5),
                revoked_unix_seconds: (record.6 != 0).then_some(record.6),
            })
        }).collect()
    }

    /// Revokes one caller-owned grant. The opaque ID is not an authorization
    /// credential; the broker independently verifies ownership.
    pub fn revoke_grant(&self, grant_id: u128) -> Result<(), PermissionClientError> {
        let connection = self.connection.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let message = connection.call_method(
            Some(BUS_NAME),
            OBJECT_PATH,
            Some(INTERFACE),
            "RevokeGrant",
            &(grant_id.to_string(),),
        ).map_err(map_transport_error)?;
        let revoked: bool = message.body().deserialize()
            .map_err(|_| PermissionClientError::InvalidResponse)?;
        if revoked { Ok(()) } else { Err(PermissionClientError::ServiceUnavailable) }
    }
}

fn map_transport_error(error: zbus::Error) -> PermissionClientError {
    match error {
        zbus::Error::MethodError(name, _, _) => {
            let name = name.as_str();
            if name.ends_with(".AccessDenied") {
                PermissionClientError::PermissionDenied
            } else if name.ends_with(".InvalidArgs") {
                PermissionClientError::InvalidRequest
            } else if name.ends_with(".LimitsExceeded") {
                PermissionClientError::InvalidResponse
            } else if name.ends_with(".Failed") {
                PermissionClientError::ServiceUnavailable
            } else {
                PermissionClientError::TransportFailure
            }
        }
        _ => PermissionClientError::TransportFailure,
    }
}
