// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2026 Alessandro Ceccarelli

//! Session-local bridge between the permission broker and the trusted Shell UI.
//!
//! The broker waits for an explicit Shell decision. Queue saturation, a closed
//! UI receiver, or a dropped response all fail closed; none can grant access.

use std::{
    sync::{
        Arc, Mutex,
        atomic::{AtomicU64, Ordering},
        mpsc::{self, Receiver, RecvTimeoutError, SyncSender, TryRecvError},
    },
    time::{Duration, Instant},
};

use aurea_desktop_api::application::{
    AuthenticatedApplication, CapabilityRequest, ConsentDecision, PermissionBrokerError,
    PermissionConsent,
};

const MAX_PENDING_CONSENT_REQUESTS: usize = 16;
const CONSENT_RESPONSE_TIMEOUT: Duration = Duration::from_secs(120);

/// Sanitized request presented to the trusted Shell surface.
pub type PermissionConsentPresentation =
    aurea_desktop_api::desktop_interaction::PermissionConsentPresentation;

/// One pending request; only the Shell-owned response sender can resolve it.
pub struct PendingPermissionConsent {
    pub presentation: PermissionConsentPresentation,
    response: SyncSender<ConsentDecision>,
    expires_at: Instant,
}

impl PendingPermissionConsent {
    /// Returns whether the broker's consent wait has already expired.
    pub fn is_expired(&self) -> bool {
        Instant::now() >= self.expires_at
    }

    /// Resolves this request exactly once. A dropped receiver means the broker
    /// timed out or shut down and the decision can no longer authorize access.
    pub fn respond(self, decision: ConsentDecision) -> Result<(), ConsentDecision> {
        self.response.send(decision).map_err(|error| error.0)
    }
}

struct ConsentQueue {
    sender: SyncSender<PendingPermissionConsent>,
    receiver: Mutex<Receiver<PendingPermissionConsent>>,
    /// Serializes enqueue against session closure so no request can enter
    /// after the controller has drained the queue.
    session_open: Mutex<bool>,
}

/// Cloneable adapter injected into the authoritative PermissionBrokerService.
#[derive(Clone)]
pub struct ShellPermissionConsent {
    queue: Arc<ConsentQueue>,
    next_request_id: Arc<AtomicU64>,
}

/// Trusted Shell-side endpoint used by the session event loop.
#[derive(Clone)]
pub struct PermissionConsentController {
    queue: Arc<ConsentQueue>,
}

impl ShellPermissionConsent {
    pub fn new() -> (Self, PermissionConsentController) {
        let (sender, receiver) = mpsc::sync_channel(MAX_PENDING_CONSENT_REQUESTS);
        let queue = Arc::new(ConsentQueue {
            sender,
            receiver: Mutex::new(receiver),
            session_open: Mutex::new(true),
        });
        (
            Self {
                queue: Arc::clone(&queue),
                next_request_id: Arc::new(AtomicU64::new(1)),
            },
            PermissionConsentController { queue },
        )
    }
}

impl PermissionConsentController {
    /// Closes consent admission and cancels requests that have not yet been
    /// presented. Requests already presented are cancelled by the Shell runtime.
    pub fn close_session(&self) {
        if let Ok(mut open) = self.queue.session_open.lock() {
            *open = false;
        } else {
            // A poisoned gate must fail closed; no new request may be admitted.
            return;
        }
        let receiver = self.queue.receiver.lock();
        let Ok(receiver) = receiver else {
            return;
        };
        while let Ok(request) = receiver.try_recv() {
            let _ = request.respond(ConsentDecision::Cancelled);
        }
    }

    /// Retrieves one request without blocking the graphical event loop.
    pub fn try_recv(&self) -> Result<PendingPermissionConsent, TryRecvError> {
        self.queue
            .receiver
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .try_recv()
    }
}

impl PermissionConsent for ShellPermissionConsent {
    fn request_consent(
        &self,
        caller: &AuthenticatedApplication,
        request: &CapabilityRequest,
    ) -> Result<ConsentDecision, PermissionBrokerError> {
        request
            .validate()
            .map_err(|_| PermissionBrokerError::InvalidRequest)?;
        let request_id = self
            .next_request_id
            .try_update(Ordering::AcqRel, Ordering::Acquire, |current| {
                current.checked_add(1)
            })
            .map_err(|_| PermissionBrokerError::StorageUnavailable)?;
        if request_id == 0 {
            return Err(PermissionBrokerError::StorageUnavailable);
        }

        let (response, answer) = mpsc::sync_channel(1);
        let pending = PendingPermissionConsent {
            presentation: PermissionConsentPresentation {
                request_id,
                application_id: caller.application_id().as_str().to_owned(),
                capability: request.capability,
                scope: request.scope,
                purpose: request.purpose.clone(),
            },
            response,
            expires_at: Instant::now() + CONSENT_RESPONSE_TIMEOUT,
        };
        {
            let open = self.queue.session_open.lock()
                .map_err(|_| PermissionBrokerError::StorageUnavailable)?;
            if !*open {
                return Ok(ConsentDecision::Cancelled);
            }
            self.queue.sender.try_send(pending)
                .map_err(|_| PermissionBrokerError::StorageUnavailable)?;
        }

        match answer.recv_timeout(CONSENT_RESPONSE_TIMEOUT) {
            Ok(decision) => Ok(decision),
            Err(RecvTimeoutError::Timeout | RecvTimeoutError::Disconnected) => {
                // A missing Shell decision is never interpreted as approval.
                Ok(ConsentDecision::Cancelled)
            }
        }
    }
}

#[cfg(test)]
#[path = "../tests/unit/permission_consent_tests.rs"]
mod tests;
