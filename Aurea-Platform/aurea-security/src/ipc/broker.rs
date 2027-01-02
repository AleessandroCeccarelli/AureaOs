// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Shield scan broker
// Copyright (C) 2026 Alessandro Ceccarelli

//! Authenticated request orchestration between local IPC and scan workers.
//!
//! The transport layer supplies peer credentials obtained from SO_PEERCRED
//! and an already-open descriptor received through SCM_RIGHTS. This module
//! never accepts paths, caller identities or resource budgets from clients.

use std::{io, os::fd::OwnedFd, sync::Arc};

use aurea_desktop_api::security::{
    ScanRequest, ScanRequestId, ScanResourceBudget, ScanTrigger, ScanWorkClass,
};
use getrandom::fill;

use crate::{
    ScanCoordinator, ScanObjectRegistry, ScanPeerIdentity, ScanSubmissionError, ScanTicket,
};

use super::protocol::{BrokerProtocolError, ScanObjectCommand};

/// Trusted policy limits applied uniformly to requests from the IPC boundary.
#[derive(Debug, Clone, Copy)]
pub struct ShieldBrokerPolicy {
    budget: ScanResourceBudget,
}

impl ShieldBrokerPolicy {
    pub const fn new(budget: ScanResourceBudget) -> Self {
        Self { budget }
    }

    pub const fn budget(self) -> ScanResourceBudget {
        self.budget
    }
}

/// Derives scheduling priority from the semantic trigger.
/// The wire client cannot select or elevate its own work class.
fn work_class_for_trigger(trigger: ScanTrigger) -> ScanWorkClass {
    match trigger {
        ScanTrigger::ExplicitUserRequest => ScanWorkClass::OnDemand,
        ScanTrigger::IntelligenceGenerationChanged => ScanWorkClass::BackgroundRevalidation,
        ScanTrigger::FirstExecution
        | ScanTrigger::ExecutableChanged
        | ScanTrigger::DownloadCompleted
        | ScanTrigger::PackageInstalled => ScanWorkClass::PreExecution,
    }
}

/// Errors at the broker boundary. Transport errors remain the server's concern.
#[derive(Debug)]
pub enum ShieldBrokerError {
    Registry(io::Error),
    Unauthorized(io::Error),
    Submission(ScanSubmissionError),
    Protocol(BrokerProtocolError),
    RandomSourceUnavailable,
    InvalidRequestIdentifier,
}

/// Trusted sink for broker authorization denials.
pub trait BrokerEventRecorder: Send + Sync {
    fn record_authorization_denial(&self) -> io::Result<()>;
}

/// Validates semantic scan triggers against authoritative platform state.
///
/// Implementations must not use the client trigger as evidence. For example,
/// FirstExecution requires a trusted execution-intent event bound to the same
/// process instance and object identity. Missing context or unavailable state
/// must deny the request.
pub trait ScanTriggerAuthorizer: Send + Sync {
    fn authorize_trigger(
        &self,
        peer: ScanPeerIdentity,
        object: aurea_desktop_api::security::ScanObjectHandle,
        trigger: ScanTrigger,
    ) -> io::Result<()>;
}

/// Fail-closed trigger policy for deployments that do not yet have an
/// authoritative execution-intent event source.
///
/// The broker invokes this validator only for priority-elevating triggers
/// (first execution, executable change, completed download and package
/// installation). This implementation deliberately rejects all such claims.
/// Explicit user requests and intelligence-generation revalidation do not
/// pass through this validator and retain their ordinary broker authorization
/// and resource-budget checks. Replace this policy only when a trusted
/// platform event source can bind the trigger to the exact live peer and
/// registered object identity.
#[derive(Debug, Default)]
pub struct DenyUnverifiedPreExecutionTriggers;

impl ScanTriggerAuthorizer for DenyUnverifiedPreExecutionTriggers {
    fn authorize_trigger(
        &self,
        _peer: ScanPeerIdentity,
        _object: aurea_desktop_api::security::ScanObjectHandle,
        _trigger: ScanTrigger,
    ) -> io::Result<()> {
        Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "pre-execution scan trigger has no authoritative platform event",
        ))
    }
}

/// Trusted broker facade shared by bounded IPC connection workers.
pub struct ShieldScanBroker {
    registry: Arc<ScanObjectRegistry>,
    coordinator: Arc<ScanCoordinator>,
    policy: ShieldBrokerPolicy,
    event_recorder: Option<Arc<dyn BrokerEventRecorder>>,
    trigger_authorizer: Option<Arc<dyn ScanTriggerAuthorizer>>,
    audit_recording_healthy: std::sync::atomic::AtomicBool,
}

impl ShieldScanBroker {
    pub fn new(
        registry: Arc<ScanObjectRegistry>,
        coordinator: Arc<ScanCoordinator>,
        policy: ShieldBrokerPolicy,
    ) -> Self {
        Self {
            registry,
            coordinator,
            policy,
            event_recorder: None,
            trigger_authorizer: None,
            audit_recording_healthy: std::sync::atomic::AtomicBool::new(true),
        }
    }

    /// Creates a broker that durably records authorization denials.
    pub fn new_with_event_recorder(
        registry: Arc<ScanObjectRegistry>,
        coordinator: Arc<ScanCoordinator>,
        policy: ShieldBrokerPolicy,
        event_recorder: Arc<dyn BrokerEventRecorder>,
    ) -> Self {
        Self {
            registry,
            coordinator,
            policy,
            event_recorder: Some(event_recorder),
            trigger_authorizer: None,
            audit_recording_healthy: std::sync::atomic::AtomicBool::new(true),
        }
    }

    /// Creates a broker that requires authoritative trigger validation.
    pub fn new_with_trigger_authorizer(
        registry: Arc<ScanObjectRegistry>,
        coordinator: Arc<ScanCoordinator>,
        policy: ShieldBrokerPolicy,
        trigger_authorizer: Arc<dyn ScanTriggerAuthorizer>,
        event_recorder: Option<Arc<dyn BrokerEventRecorder>>,
    ) -> Self {
        Self {
            registry,
            coordinator,
            policy,
            event_recorder,
            trigger_authorizer: Some(trigger_authorizer),
            audit_recording_healthy: std::sync::atomic::AtomicBool::new(true),
        }
    }

    /// None means no recorder was configured; false means a denial could not
    /// be durably recorded during this broker lifetime.
    pub fn audit_recording_healthy(&self) -> Option<bool> {
        self.event_recorder.as_ref().map(|_| {
            self.audit_recording_healthy
                .load(std::sync::atomic::Ordering::Acquire)
        })
    }

    fn record_denial(&self) {
        if let Some(recorder) = &self.event_recorder
            && recorder.record_authorization_denial().is_err()
        {
            self.audit_recording_healthy
                .store(false, std::sync::atomic::Ordering::Release);
        }
    }

    /// Applies peer-level authorization before any descriptor is accepted.
    pub fn authorize_peer(&self, peer: ScanPeerIdentity) -> Result<(), ShieldBrokerError> {
        peer.ensure_alive().map_err(ShieldBrokerError::Unauthorized)?;
        self.coordinator.authorize_peer(peer.clone()).map_err(|error| {
            self.record_denial();
            ShieldBrokerError::Unauthorized(error)
        })
    }

    /// Stores a read-only regular-file descriptor against kernel peer identity.
    pub fn register_object(
        &self,
        peer: ScanPeerIdentity,
        descriptor: OwnedFd,
    ) -> Result<[u8; 16], ShieldBrokerError> {
        peer.ensure_alive().map_err(ShieldBrokerError::Unauthorized)?;
        let handle = self
            .registry
            .register_readonly(peer, descriptor)
            .map_err(ShieldBrokerError::Registry)?;
        Ok(*handle.as_bytes())
    }

    /// Submits an object scan using only trusted, broker-owned resource limits.
    pub fn submit_scan(
        &self,
        peer: ScanPeerIdentity,
        payload: &[u8],
    ) -> Result<ScanTicket, ShieldBrokerError> {
        let command = ScanObjectCommand::decode(payload).map_err(ShieldBrokerError::Protocol)?;

        // A client cannot promote its own request to PreExecution. The
        // authoritative validator must corroborate trigger semantics against
        // trusted platform events and the exact registered object handle.
        let requires_authoritative_context = matches!(
            command.trigger,
            ScanTrigger::FirstExecution
                | ScanTrigger::ExecutableChanged
                | ScanTrigger::DownloadCompleted
                | ScanTrigger::PackageInstalled
        );
        if requires_authoritative_context {
            let authorized = self.trigger_authorizer.as_ref().is_some_and(|authorizer| {
                authorizer
                    .authorize_trigger(peer.clone(), command.object, command.trigger)
                    .is_ok()
            });
            if !authorized {
                self.record_denial();
                return Err(ShieldBrokerError::Unauthorized(io::Error::new(
                    io::ErrorKind::PermissionDenied,
                    "scan trigger lacks authoritative execution context",
                )));
            }
        }

        let mut request_id = [0_u8; 16];
        fill(&mut request_id).map_err(|_| ShieldBrokerError::RandomSourceUnavailable)?;
        let request_id = ScanRequestId::new(request_id)
            .map_err(|_| ShieldBrokerError::InvalidRequestIdentifier)?;
        let request = ScanRequest::new(
            request_id,
            command.object,
            command.trigger,
            work_class_for_trigger(command.trigger),
            self.policy.budget,
        );
        peer.ensure_alive().map_err(|error| ShieldBrokerError::Unauthorized(error))?;
        self.coordinator.submit(peer, request).map_err(|error| {
            if matches!(&error, ScanSubmissionError::Unauthorized(_)) {
                self.record_denial();
            }
            ShieldBrokerError::Submission(error)
        })
    }

    /// A peer may revoke only handles registered by its own kernel identity.
    pub fn revoke_object(
        &self,
        peer: ScanPeerIdentity,
        payload: &[u8],
    ) -> Result<bool, ShieldBrokerError> {
        peer.ensure_alive().map_err(ShieldBrokerError::Unauthorized)?;
        let handle =
            super::protocol::decode_handle_payload(payload).map_err(ShieldBrokerError::Protocol)?;
        self.registry
            .revoke_for_peer(handle, peer)
            .map_err(ShieldBrokerError::Registry)
    }
}
