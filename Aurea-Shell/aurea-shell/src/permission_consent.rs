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

    fn pending(
        sender: &SyncSender<PendingPermissionConsent>,
    ) -> PendingPermissionConsent {
        let (response, answer) = mpsc::sync_channel(1);
        sender
            .try_send(PendingPermissionConsent {
                presentation: PermissionConsentPresentation {
                    request_id: 7,
                    application_id: "it.aurea.testapp".to_owned(),
                    capability: ApplicationCapability::ClipboardRead,
                    scope: PermissionScope::Session,
                    purpose: "Read the current clipboard selection".to_owned(),
                },
                response,
            })
            .unwrap();
        let receiver = answer;
        let _ = receiver;
        // The controller owns the only public receive path.
        unreachable!("pending helper is not used")
    }

    #[test]
    fn shell_controller_receives_only_bounded_pending_requests() {
        let (consent, shell) = ShellPermissionConsent::new();
        let (response, _answer) = mpsc::sync_channel(1);
        consent.queue.sender.try_send(PendingPermissionConsent {
            presentation: PermissionConsentPresentation {
                request_id: 1,
                application_id: "it.aurea.testapp".to_owned(),
                capability: ApplicationCapability::ClipboardRead,
                scope: PermissionScope::Session,
                purpose: "Read the current clipboard selection".to_owned(),
            },
            response,
        }).unwrap();

        let received = shell.try_recv().unwrap();
        assert_eq!(received.presentation.request_id, 1);
        assert_eq!(received.presentation.application_id, "it.aurea.testapp");
        assert_eq!(received.presentation.capability, ApplicationCapability::ClipboardRead);
    }

    #[test]
    fn shell_decision_is_delivered_once_to_the_waiting_broker() {
        let (response, answer) = mpsc::sync_channel(1);
        let pending = PendingPermissionConsent {
            presentation: PermissionConsentPresentation {
                request_id: 2,
                application_id: "it.aurea.testapp".to_owned(),
                capability: ApplicationCapability::ClipboardWrite,
                scope: PermissionScope::Session,
                purpose: "Publish clipboard content".to_owned(),
            },
            response,
        };
        pending.respond(ConsentDecision::Approved).unwrap();
        assert_eq!(answer.try_recv(), Ok(ConsentDecision::Approved));
    }

    #[test]
    fn dropped_broker_receiver_rejects_late_shell_decision() {
        let (response, answer) = mpsc::sync_channel(1);
        let pending = PendingPermissionConsent {
            presentation: PermissionConsentPresentation {
                request_id: 3,
                application_id: "it.aurea.testapp".to_owned(),
                capability: ApplicationCapability::ClipboardRead,
                scope: PermissionScope::Session,
                purpose: "Read the current clipboard selection".to_owned(),
            },
            response,
        };
        drop(answer);
        assert_eq!(
            pending.respond(ConsentDecision::Approved),
            Err(ConsentDecision::Approved)
        );
    }
}
