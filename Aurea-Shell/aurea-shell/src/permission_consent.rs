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
    time::Duration,
};

use aurea_desktop_api::application::{
    ApplicationCapability, AuthenticatedApplication, CapabilityRequest, ConsentDecision,
    PermissionBrokerError, PermissionConsent, PermissionScope,
};

const MAX_PENDING_CONSENT_REQUESTS: usize = 16;
const CONSENT_RESPONSE_TIMEOUT: Duration = Duration::from_secs(120);

/// Sanitized request presented to the trusted Shell surface.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PermissionConsentPresentation {
    pub request_id: u64,
    pub application_id: String,
    pub capability: ApplicationCapability,
    pub scope: PermissionScope,
    pub purpose: String,
}

/// One pending request; only the Shell-owned response sender can resolve it.
pub struct PendingPermissionConsent {
    pub presentation: PermissionConsentPresentation,
    response: SyncSender<ConsentDecision>,
}

impl PendingPermissionConsent {
    /// Resolves this request exactly once. A dropped receiver means the broker
    /// timed out or shut down and the decision can no longer authorize access.
    pub fn respond(self, decision: ConsentDecision) -> Result<(), ConsentDecision> {
        self.response.send(decision).map_err(|error| error.0)
    }
}

struct ConsentQueue {
    sender: SyncSender<PendingPermissionConsent>,
    receiver: Mutex<Receiver<PendingPermissionConsent>>,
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
        request.validate().map_err(|_| PermissionBrokerError::InvalidRequest)?;
        let request_id = self
            .next_request_id
            .fetch_update(Ordering::AcqRel, Ordering::Acquire, |current| {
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
        };
        self.queue
            .sender
            .try_send(pending)
            .map_err(|_| PermissionBrokerError::StorageUnavailable)?;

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
mod tests {
    use super::*;
    use aurea_desktop_api::application::{
        ApiVersion, ApplicationId, AuthenticatedApplication,
    };
    use std::{thread, time::Duration};

    fn caller() -> AuthenticatedApplication {
        AuthenticatedApplication::from_verified_transport(
            ApplicationId::new("it.aurea.testapp").unwrap(),
            "session-test".to_owned(),
            vec![ApplicationCapability::ClipboardRead],
        )
    }

    fn request() -> CapabilityRequest {
        CapabilityRequest {
            capability: ApplicationCapability::ClipboardRead,
            scope: PermissionScope::Session,
            purpose: "Read the current clipboard selection".to_owned(),
        }
    }

    #[test]
    fn broker_waits_for_explicit_shell_approval() {
        let (consent, shell) = ShellPermissionConsent::new();
        let worker = thread::spawn(move || consent.request_consent(&caller(), &request()));
        let pending = loop {
            match shell.try_recv() {
                Ok(pending) => break pending,
                Err(TryRecvError::Empty) => thread::sleep(Duration::from_millis(1)),
                Err(TryRecvError::Disconnected) => panic!("consent queue disconnected"),
            }
        };
        assert_eq!(pending.presentation.application_id, "it.aurea.testapp");
        assert_eq!(pending.presentation.capability, ApplicationCapability::ClipboardRead);
        pending.respond(ConsentDecision::Approved).unwrap();
        assert_eq!(worker.join().unwrap(), Ok(ConsentDecision::Approved));
    }

    #[test]
    fn explicit_denial_is_returned_without_becoming_approval() {
        let (consent, shell) = ShellPermissionConsent::new();
        let worker = thread::spawn(move || consent.request_consent(&caller(), &request()));
        let pending = loop {
            match shell.try_recv() {
                Ok(pending) => break pending,
                Err(TryRecvError::Empty) => thread::sleep(Duration::from_millis(1)),
                Err(TryRecvError::Disconnected) => panic!("consent queue disconnected"),
            }
        };
        pending.respond(ConsentDecision::Denied).unwrap();
        assert_eq!(worker.join().unwrap(), Ok(ConsentDecision::Denied));
    }

    #[test]
    fn dropped_shell_response_cancels_the_request() {
        let (consent, shell) = ShellPermissionConsent::new();
        let worker = thread::spawn(move || consent.request_consent(&caller(), &request()));
        let pending = loop {
            match shell.try_recv() {
                Ok(pending) => break pending,
                Err(TryRecvError::Empty) => thread::sleep(Duration::from_millis(1)),
                Err(TryRecvError::Disconnected) => panic!("consent queue disconnected"),
            }
        };
        drop(pending);
        assert_eq!(worker.join().unwrap(), Ok(ConsentDecision::Cancelled));
    }
}
