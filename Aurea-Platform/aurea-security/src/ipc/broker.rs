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

/// Trusted broker facade shared by bounded IPC connection workers.
pub struct ShieldScanBroker {
    registry: Arc<ScanObjectRegistry>,
    coordinator: Arc<ScanCoordinator>,
    policy: ShieldBrokerPolicy,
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
        }
    }

    /// Applies peer-level authorization before any descriptor is accepted.
    pub fn authorize_peer(&self, peer: ScanPeerIdentity) -> Result<(), ShieldBrokerError> {
        self.coordinator
            .authorize_peer(peer)
            .map_err(ShieldBrokerError::Unauthorized)
    }

    /// Stores a read-only regular-file descriptor against kernel peer identity.
    pub fn register_object(
        &self,
        peer: ScanPeerIdentity,
        descriptor: OwnedFd,
    ) -> Result<[u8; 16], ShieldBrokerError> {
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
        self.coordinator
            .submit(peer, request)
            .map_err(ShieldBrokerError::Submission)
    }

    /// A peer may revoke only handles registered by its own kernel identity.
    pub fn revoke_object(
        &self,
        peer: ScanPeerIdentity,
        payload: &[u8],
    ) -> Result<bool, ShieldBrokerError> {
        let handle =
            super::protocol::decode_handle_payload(payload).map_err(ShieldBrokerError::Protocol)?;
        self.registry
            .revoke_for_peer(handle, peer)
            .map_err(ShieldBrokerError::Registry)
    }
}
