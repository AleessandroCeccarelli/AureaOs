// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — authenticated D-Bus permission gate
// Copyright (C) 2026 Alessandro Ceccarelli

//! Shared D-Bus-to-PermissionBroker boundary for trusted AureaOS services.
//!
//! The unique sender is read only from the received message header. Identity
//! is resolved for every operation; no caller or grant decision is cached.

use std::sync::Arc;

use aurea_desktop_api::application::{
    ApplicationCapability, AuthenticatedApplication, CapabilityRequest,
    IdentityResolutionError, PermissionBroker, PermissionBrokerError, PermissionDecision,
};
use zbus::message::Header;

use super::LinuxSessionBusCallerResolver;

/// Result of authenticating and authorizing one D-Bus operation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DbusPermissionGateError {
    Identity(IdentityResolutionError),
    CapabilityNotDeclared,
    GrantMissing,
    RequestDenied,
    BrokerUnavailable,
}

impl From<IdentityResolutionError> for DbusPermissionGateError {
    fn from(error: IdentityResolutionError) -> Self {
        Self::Identity(error)
    }
}

/// Reusable, fail-closed authorization boundary for AureaOS D-Bus services.
pub struct AuthenticatedDbusPermissionGate {
    callers: LinuxSessionBusCallerResolver,
    permissions: Arc<dyn PermissionBroker>,
}

impl AuthenticatedDbusPermissionGate {
    pub fn new(
        callers: LinuxSessionBusCallerResolver,
        permissions: Arc<dyn PermissionBroker>,
    ) -> Self {
        Self { callers, permissions }
    }

    fn authenticate(
        &self,
        header: &Header<'_>,
    ) -> Result<AuthenticatedApplication, DbusPermissionGateError> {
        let sender = header
            .sender()
            .ok_or(DbusPermissionGateError::Identity(
                IdentityResolutionError::InvalidBusSender,
            ))?;
        self.callers.resolve(&sender.to_string()).map_err(Into::into)
    }

    /// Requests a capability through the authoritative broker after deriving
    /// the application identity from the actual incoming D-Bus message.
    /// The caller must display only the returned decision; consent is never
    /// inferred from transport success.
    pub fn request_capability(
        &self,
        header: &Header<'_>,
        request: CapabilityRequest,
    ) -> Result<PermissionDecision, DbusPermissionGateError> {
        let caller = self.authenticate(header)?;
        if !caller.declares(request.capability) {
            return Ok(PermissionDecision::Denied);
        }
        self.permissions
            .request_capability(&caller, request)
            .map_err(map_broker_error)
    }

    /// Re-authenticates the message sender and checks the current grant for
    /// one protected operation. The returned caller context is valid only for
    /// this operation; services must not cache it as an authorization token.
    pub fn authorize(
        &self,
        header: &Header<'_>,
        capability: ApplicationCapability,
    ) -> Result<AuthenticatedApplication, DbusPermissionGateError> {
        let caller = self.authenticate(header)?;
        if !caller.declares(capability) {
            return Err(DbusPermissionGateError::CapabilityNotDeclared);
        }
        match self.permissions.has_active_grant(&caller, capability) {
            Ok(true) => Ok(caller),
            Ok(false) => Err(DbusPermissionGateError::GrantMissing),
            Err(_) => Err(DbusPermissionGateError::BrokerUnavailable),
        }
    }

    /// Ends only the authenticated application's current session grants.
    /// This must be called from a trusted session-lifecycle event, not exposed
    /// as an unrestricted application method.
    pub fn end_authenticated_session(
        &self,
        header: &Header<'_>,
    ) -> Result<u64, DbusPermissionGateError> {
        let caller = self.authenticate(header)?;
        self.permissions
            .end_session(&caller)
            .map_err(map_broker_error)
    }
}

fn map_broker_error(error: PermissionBrokerError) -> DbusPermissionGateError {
    match error {
        PermissionBrokerError::IdentityUnavailable => DbusPermissionGateError::Identity(
            IdentityResolutionError::ApplicationNotInstalled,
        ),
        PermissionBrokerError::PermissionDenied => DbusPermissionGateError::RequestDenied,
        PermissionBrokerError::InvalidRequest
        | PermissionBrokerError::PolicyUnavailable
        | PermissionBrokerError::StorageUnavailable
        | PermissionBrokerError::GrantNotFound => DbusPermissionGateError::BrokerUnavailable,
    }
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn broker_denial_is_not_reported_as_missing_grant() {
        assert_eq!(
            map_broker_error(PermissionBrokerError::PermissionDenied),
            DbusPermissionGateError::RequestDenied
        );
    }

    #[test]
    fn storage_and_policy_failures_remain_unavailable() {
        assert_eq!(
            map_broker_error(PermissionBrokerError::StorageUnavailable),
            DbusPermissionGateError::BrokerUnavailable
        );
        assert_eq!(
            map_broker_error(PermissionBrokerError::PolicyUnavailable),
            DbusPermissionGateError::BrokerUnavailable
        );
    }
}
