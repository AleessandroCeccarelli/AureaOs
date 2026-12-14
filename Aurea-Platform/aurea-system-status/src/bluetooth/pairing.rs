// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! User-mediated BlueZ Agent1 pairing request broker.
//!
//! This module is the boundary between BlueZ agent callbacks and the Settings
//! confirmation UI. It deliberately contains no UI code and never decides on
//! behalf of the user. The D-Bus Agent1 adapter will use PairingAgentClient;
//! Shell/Settings consumes prompts through PairingRequestBroker.

use aurea_desktop_api::credential_interaction::{SecretInput, SecretInputKind};
use zeroize::Zeroize;

use std::{
    collections::HashMap,
    sync::{
        Arc, Mutex,
        atomic::{AtomicU64, Ordering},
        mpsc::{self, Receiver, RecvTimeoutError, SyncSender, TryRecvError, TrySendError},
    },
    time::Duration,
};

const MAX_PENDING_PROMPTS: usize = 16;
const DEFAULT_DECISION_TIMEOUT: Duration = Duration::from_secs(90);
const MAX_PIN_BYTES: usize = 16;
const MAX_PASSKEY: u32 = 999_999;

/// The kind of user interaction requested by BlueZ Agent1.
#[derive(Clone, PartialEq, Eq)]
pub enum PairingPromptKind {
    /// Ask the user to enter a PIN required by a legacy peer.
    RequestPinCode,
    /// Ask the user to enter a six-digit passkey shown by the peer.
    RequestPasskey,
    /// Ask the user to compare and confirm the same number on both devices.
    ConfirmPasskey { passkey: u32 },
    /// Ask whether an incoming peer may complete pairing.
    AuthorizePairing,
    /// Ask whether a peer may use a specific Bluetooth service.
    AuthorizeService { uuid: String },
    /// Inform the user of a passkey displayed by this computer.
    DisplayPasskey { passkey: u32, entered: u16 },
    /// Inform the user that the peer requested a passkey display update.
    DisplayPinCode { pin_code: String },
}

impl std::fmt::Debug for PairingPromptKind {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::RequestPinCode => formatter.write_str("RequestPinCode"),
            Self::RequestPasskey => formatter.write_str("RequestPasskey"),
            Self::ConfirmPasskey { .. } => formatter.write_str("ConfirmPasskey([REDACTED])"),
            Self::AuthorizePairing => formatter.write_str("AuthorizePairing"),
            Self::AuthorizeService { uuid } => formatter
                .debug_struct("AuthorizeService")
                .field("uuid", uuid)
                .finish(),
            Self::DisplayPasskey { .. } => formatter.write_str("DisplayPasskey([REDACTED])"),
            Self::DisplayPinCode { .. } => formatter.write_str("DisplayPinCode([REDACTED])"),
        }
    }
}

impl Drop for PairingPromptKind {
    fn drop(&mut self) {
        if let Self::DisplayPinCode { pin_code } = self {
            pin_code.zeroize();
        }
    }
}

/// A prompt delivered to the Settings confirmation flow.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PairingPrompt {
    pub request_id: u64,
    /// Session-local BlueZ object path; Bluetooth addresses are not exposed.
    pub device_path: String,
    pub kind: PairingPromptKind,
}

/// Explicit decision returned by the user-facing Settings flow.
#[derive(Debug)]
pub enum PairingDecision {
    Accept,
    Reject,
    ProvidePinCode(SecretInput),
    ProvidePasskey(SecretInput),
    Cancel,
}

impl PairingDecision {
    fn is_valid_for(&self, kind: &PairingPromptKind) -> bool {
        match (kind, self) {
            (PairingPromptKind::RequestPinCode, Self::ProvidePinCode(secret)) => {
                secret.kind() == SecretInputKind::BluetoothPin
            }
            (PairingPromptKind::RequestPasskey, Self::ProvidePasskey(secret)) => {
                matches!(secret.kind(), SecretInputKind::NumericCode { digits: 6 })
                    && secret
                        .numeric_value()
                        .is_some_and(|value| value <= MAX_PASSKEY)
            }
            (
                PairingPromptKind::ConfirmPasskey { .. },
                Self::Accept | Self::Reject | Self::Cancel,
            )
            | (PairingPromptKind::AuthorizePairing, Self::Accept | Self::Reject | Self::Cancel)
            | (
                PairingPromptKind::AuthorizeService { .. },
                Self::Accept | Self::Reject | Self::Cancel,
            ) => true,
            _ => false,
        }
    }
}

struct PendingPrompt {
    device_path: String,
    kind: PairingPromptKind,
    response: SyncSender<PairingDecision>,
}

struct BrokerInner {
    prompts: SyncSender<PairingPrompt>,
    pending: Mutex<HashMap<u64, PendingPrompt>>,
    next_id: AtomicU64,
    decision_timeout: Duration,
}

/// Cloneable endpoint intended for the future BlueZ Agent1 D-Bus adapter.
#[derive(Clone)]
pub struct PairingAgentClient {
    inner: Arc<BrokerInner>,
}

impl PairingAgentClient {
    /// Publishes a prompt and waits for an explicit user decision.
    ///
    /// Call only from the dedicated BlueZ agent worker, never from the Shell
    /// event loop. Missing UI, queue saturation and timeout all fail closed.
    pub fn request_decision(
        &self,
        device_path: impl Into<String>,
        kind: PairingPromptKind,
    ) -> Result<PairingDecision, PairingRequestError> {
        if !matches!(
            &kind,
            PairingPromptKind::RequestPinCode
                | PairingPromptKind::RequestPasskey
                | PairingPromptKind::ConfirmPasskey { .. }
                | PairingPromptKind::AuthorizePairing
                | PairingPromptKind::AuthorizeService { .. }
        ) {
            return Err(PairingRequestError::InvalidPrompt);
        }
        let device_path = device_path.into();
        let request_id = self.inner.next_id.fetch_add(1, Ordering::Relaxed);
        let (response_sender, response_receiver) = mpsc::sync_channel(1);
        {
            let mut pending = self
                .inner
                .pending
                .lock()
                .map_err(|_| PairingRequestError::Unavailable)?;
            pending.insert(
                request_id,
                PendingPrompt {
                    device_path: device_path.clone(),
                    kind: kind.clone(),
                    response: response_sender,
                },
            );
        }

        let prompt = PairingPrompt {
            request_id,
            device_path,
            kind,
        };
        if let Err(error) = self.inner.prompts.try_send(prompt) {
            if let Ok(mut pending) = self.inner.pending.lock() {
                pending.remove(&request_id);
            }
            return Err(match error {
                TrySendError::Full(_) => PairingRequestError::Busy,
                TrySendError::Disconnected(_) => PairingRequestError::Unavailable,
            });
        }

        match response_receiver.recv_timeout(self.inner.decision_timeout) {
            Ok(decision) => Ok(decision),
            Err(RecvTimeoutError::Timeout) => {
                if let Ok(mut pending) = self.inner.pending.lock() {
                    pending.remove(&request_id);
                }
                Err(PairingRequestError::TimedOut)
            }
            Err(RecvTimeoutError::Disconnected) => Err(PairingRequestError::Cancelled),
        }
    }

    /// Cancels every currently pending Agent1 request. BlueZ Agent1's
    /// Cancel and Release callbacks do not identify a request or device.
    pub fn cancel_all_pending(&self) -> usize {
        let Ok(mut pending) = self.inner.pending.lock() else {
            return 0;
        };
        let entries = std::mem::take(&mut *pending);
        let count = entries.len();
        for (_, entry) in entries {
            let _ = entry.response.try_send(PairingDecision::Cancel);
        }
        count
    }

    /// Publishes an informational Agent1 event such as DisplayPasskey without
    /// waiting for a user decision.
    pub fn notify(
        &self,
        device_path: impl Into<String>,
        kind: PairingPromptKind,
    ) -> Result<u64, PairingRequestError> {
        if !matches!(
            &kind,
            PairingPromptKind::DisplayPasskey { .. } | PairingPromptKind::DisplayPinCode { .. }
        ) {
            return Err(PairingRequestError::InvalidPrompt);
        }
        if let PairingPromptKind::DisplayPinCode { pin_code } = &kind {
            if pin_code.is_empty()
                || pin_code.len() > MAX_PIN_BYTES
                || pin_code.as_bytes().contains(&0)
            {
                return Err(PairingRequestError::InvalidPrompt);
            }
        }
        let request_id = self.inner.next_id.fetch_add(1, Ordering::Relaxed);
        self.inner
            .prompts
            .try_send(PairingPrompt {
                request_id,
                device_path: device_path.into(),
                kind,
            })
            .map_err(|error| match error {
                TrySendError::Full(_) => PairingRequestError::Busy,
                TrySendError::Disconnected(_) => PairingRequestError::Unavailable,
            })?;
        Ok(request_id)
    }
}

/// Settings-side endpoint for consuming prompts and returning decisions.
pub struct PairingRequestBroker {
    receiver: Receiver<PairingPrompt>,
    inner: Arc<BrokerInner>,
}

impl PairingRequestBroker {
    /// Creates the UI broker and its corresponding BlueZ agent client.
    pub fn new() -> (Self, PairingAgentClient) {
        Self::with_decision_timeout(DEFAULT_DECISION_TIMEOUT)
    }

    /// Creates a broker with an explicit timeout, useful for lifecycle policy
    /// and deterministic tests.
    pub fn with_decision_timeout(timeout: Duration) -> (Self, PairingAgentClient) {
        let (sender, receiver) = mpsc::sync_channel(MAX_PENDING_PROMPTS);
        let inner = Arc::new(BrokerInner {
            prompts: sender,
            pending: Mutex::new(HashMap::new()),
            next_id: AtomicU64::new(1),
            decision_timeout: timeout,
        });
        (
            Self {
                receiver,
                inner: Arc::clone(&inner),
            },
            PairingAgentClient { inner },
        )
    }

    /// Receives one pending prompt without blocking the Shell event loop.
    pub fn try_recv(&self) -> Result<PairingPrompt, TryRecvError> {
        self.receiver.try_recv()
    }

    /// Cancels every pending Agent1 prompt when the BlueZ service becomes unavailable.
    pub fn cancel_all_pending(&self) -> usize {
        let Ok(mut pending) = self.inner.pending.lock() else {
            return 0;
        };
        let entries = std::mem::take(&mut *pending);
        let count = entries.len();
        for (_, entry) in entries {
            let _ = entry.response.try_send(PairingDecision::Cancel);
        }
        count
    }

    /// Returns an explicit user decision to the waiting Agent1 callback.
    pub fn respond(
        &self,
        request_id: u64,
        decision: PairingDecision,
    ) -> Result<(), PairingRequestError> {
        let mut pending = self
            .inner
            .pending
            .lock()
            .map_err(|_| PairingRequestError::Unavailable)?;
        let entry = pending
            .get(&request_id)
            .ok_or(PairingRequestError::StaleRequest)?;
        if !decision.is_valid_for(&entry.kind) {
            return Err(PairingRequestError::InvalidDecision);
        }
        let response = entry.response.clone();
        response
            .try_send(decision)
            .map_err(|_| PairingRequestError::StaleRequest)?;
        pending.remove(&request_id);
        Ok(())
    }

    /// Cancels a pending prompt when BlueZ reports Cancel or Release.
    pub fn cancel(&self, request_id: u64) -> bool {
        let Ok(mut pending) = self.inner.pending.lock() else {
            return false;
        };
        let Some(entry) = pending.remove(&request_id) else {
            return false;
        };
        let _ = entry.response.try_send(PairingDecision::Cancel);
        true
    }

    /// Cancels every pending prompt belonging to a device.
    pub fn cancel_device(&self, device_path: &str) -> usize {
        let Ok(mut pending) = self.inner.pending.lock() else {
            return 0;
        };
        let request_ids: Vec<u64> = pending
            .iter()
            .filter_map(|(id, entry)| (entry.device_path == device_path).then_some(*id))
            .collect();
        let mut cancelled = 0;
        for request_id in request_ids {
            if let Some(entry) = pending.remove(&request_id) {
                let _ = entry.response.try_send(PairingDecision::Cancel);
                cancelled += 1;
            }
        }
        cancelled
    }

    /// Reports whether a request ID still owns a live Agent1 response channel.
    pub fn is_pending(&self, request_id: u64) -> bool {
        self.inner
            .pending
            .lock()
            .map(|pending| pending.contains_key(&request_id))
            .unwrap_or(false)
    }

    /// Number of requests still awaiting a user decision.
    pub fn pending_count(&self) -> usize {
        self.inner
            .pending
            .lock()
            .map(|pending| pending.len())
            .unwrap_or(0)
    }
}

/// Fail-closed outcomes for the Agent1-to-Settings request lifecycle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PairingRequestError {
    Busy,
    Unavailable,
    TimedOut,
    Cancelled,
    StaleRequest,
    InvalidDecision,
    InvalidPrompt,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pin_decision_requires_a_bluetooth_pin_secret() {
        let pin = SecretInput::new("1234".to_owned(), SecretInputKind::BluetoothPin)
            .expect("valid Bluetooth PIN");
        let wrong_kind = SecretInput::new(
            "1234".to_owned(),
            SecretInputKind::Password { max_bytes: 16 },
        )
        .expect("valid generic password");

        assert!(
            PairingDecision::ProvidePinCode(pin).is_valid_for(&PairingPromptKind::RequestPinCode)
        );
        assert!(
            !PairingDecision::ProvidePinCode(wrong_kind)
                .is_valid_for(&PairingPromptKind::RequestPinCode)
        );
    }

    #[test]
    fn passkey_decision_requires_a_six_digit_numeric_secret() {
        let passkey = SecretInput::new(
            "000042".to_owned(),
            SecretInputKind::NumericCode { digits: 6 },
        )
        .expect("valid passkey");
        assert!(
            PairingDecision::ProvidePasskey(passkey)
                .is_valid_for(&PairingPromptKind::RequestPasskey)
        );

        let short_code =
            SecretInput::new("42".to_owned(), SecretInputKind::NumericCode { digits: 2 })
                .expect("valid two digit code");
        assert!(
            !PairingDecision::ProvidePasskey(short_code)
                .is_valid_for(&PairingPromptKind::RequestPasskey)
        );
    }

    #[test]
    fn cancel_all_pending_unblocks_every_agent_request() {
        let (broker, agent) = PairingRequestBroker::with_decision_timeout(Duration::from_secs(2));
        let mut workers = Vec::new();
        for index in 0..4 {
            let client = agent.clone();
            workers.push(std::thread::spawn(move || {
                client.request_decision(
                    format!("/org/bluez/hci0/dev_00_00_00_00_00_{index:02X}"),
                    PairingPromptKind::AuthorizePairing,
                )
            }));
        }

        for _ in 0..100 {
            if broker.pending_count() == 4 {
                break;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(broker.pending_count(), 4);
        assert_eq!(agent.cancel_all_pending(), 4);
        for worker in workers {
            assert!(matches!(
                worker.join().expect("agent worker"),
                Ok(PairingDecision::Cancel)
            ));
        }
        assert_eq!(broker.pending_count(), 0);
    }

    #[test]
    fn cancelled_device_does_not_cancel_another_peers_request() {
        let (broker, agent) = PairingRequestBroker::with_decision_timeout(Duration::from_secs(2));
        let first = agent.clone();
        let first_worker = std::thread::spawn(move || {
            first.request_decision("/org/bluez/hci0/dev_A", PairingPromptKind::AuthorizePairing)
        });
        let second = agent.clone();
        let second_worker = std::thread::spawn(move || {
            second.request_decision("/org/bluez/hci0/dev_B", PairingPromptKind::AuthorizePairing)
        });

        for _ in 0..100 {
            if broker.pending_count() == 2 {
                break;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(broker.cancel_device("/org/bluez/hci0/dev_A"), 1);
        let mut surviving = None;
        for _ in 0..2 {
            let prompt = broker.try_recv().expect("prompt remains queued");
            if prompt.device_path == "/org/bluez/hci0/dev_B" {
                surviving = Some(prompt);
            }
        }
        let surviving = surviving.expect("unrelated peer prompt remains queued");
        broker
            .respond(surviving.request_id, PairingDecision::Accept)
            .expect("accept second peer");
        assert!(matches!(
            first_worker.join().expect("first worker"),
            Ok(PairingDecision::Cancel)
        ));
        assert!(matches!(
            second_worker.join().expect("second worker"),
            Ok(PairingDecision::Accept)
        ));
        assert_eq!(broker.pending_count(), 0);
    }

    #[test]
    fn expired_agent_request_cannot_be_answered_later() {
        let (broker, agent) =
            PairingRequestBroker::with_decision_timeout(Duration::from_millis(20));
        let worker = std::thread::spawn(move || {
            agent.request_decision("/org/bluez/hci0/dev_A", PairingPromptKind::AuthorizePairing)
        });
        let prompt = broker.try_recv().expect("prompt delivered");
        assert!(matches!(
            worker.join().expect("agent worker"),
            Err(PairingRequestError::TimedOut)
        ));
        assert_eq!(broker.pending_count(), 0);
        assert_eq!(
            broker.respond(prompt.request_id, PairingDecision::Accept),
            Err(PairingRequestError::StaleRequest)
        );
    }

    #[test]
    fn prompt_debug_does_not_disclose_display_pin() {
        let prompt = PairingPrompt {
            request_id: 7,
            device_path: "/org/bluez/hci0/dev_A".to_owned(),
            kind: PairingPromptKind::DisplayPinCode {
                pin_code: "sensitive-pin".to_owned(),
            },
        };
        let rendered = format!("{prompt:?}");
        assert!(!rendered.contains("sensitive-pin"));
        assert!(rendered.contains("REDACTED"));
    }

    #[test]
    fn credential_decisions_cannot_answer_non_credential_prompts() {
        let pin = SecretInput::new("1234".to_owned(), SecretInputKind::BluetoothPin)
            .expect("valid Bluetooth PIN");
        assert!(
            !PairingDecision::ProvidePinCode(pin)
                .is_valid_for(&PairingPromptKind::AuthorizePairing)
        );
    }
}
