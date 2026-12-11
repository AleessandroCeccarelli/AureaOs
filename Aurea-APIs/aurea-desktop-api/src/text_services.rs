// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

//! Technology-independent contracts for shared text-input services.
//!
//! These types describe requests and outcomes only. They do not grant an
//! application permission to inject text into another application's surface.
//! Providers must authenticate the caller and validate the active target at
//! the point of delivery.

/// Maximum UTF-8 byte length accepted for one text insertion request.
pub const MAX_TEXT_INSERTION_BYTES: usize = 4000;

/// Maximum number of text insertion requests admitted before the compositor drains them.
pub const MAX_PENDING_TEXT_INSERTIONS: usize = 32;

/// Availability of the system text-input delivery capability.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TextInputAvailability {
    /// No trusted provider is connected or the capability was withdrawn.
    #[default]
    Unavailable,
    /// The provider is connected, but there is no active text-input target.
    Inactive,
    /// A text-input target is currently available to an authorized provider.
    Active,
}

/// A validated request to insert text into the caller's own active text target.
///
/// Construction enforces size and NUL constraints shared by every client.
/// Authorization and focus validation remain provider responsibilities.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextInsertionRequest {
    text: String,
}

impl TextInsertionRequest {
    /// Creates a bounded insertion request.
    pub fn new(text: impl Into<String>) -> Result<Self, TextInsertionError> {
        let text = text.into();
        if text.is_empty() {
            return Err(TextInsertionError::Empty);
        }
        if text.len() > MAX_TEXT_INSERTION_BYTES {
            return Err(TextInsertionError::TooLarge);
        }
        if text.as_bytes().contains(&0) {
            return Err(TextInsertionError::ContainsNul);
        }
        Ok(Self { text })
    }

    /// Returns the validated text payload.
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Consumes the request and returns its text payload.
    pub fn into_text(self) -> String {
        self.text
    }
}

/// Validation failures that can be handled before contacting a provider.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextInsertionError {
    Empty,
    TooLarge,
    ContainsNul,
}

/// Outcome reported by the trusted text-input provider.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextInsertionOutcome {
    /// The provider accepted and flushed the insertion request.
    Accepted,
    /// The requesting application has no active text-input target.
    InactiveTarget,
    /// The text-input provider is unavailable.
    Unavailable,
    /// The caller is not authorized for this operation.
    PermissionDenied,
    /// The target changed before delivery; no insertion was performed.
    StaleTarget,
    /// The provider could not deliver the request.
    TransportFailure,
}

/// One bounded request queued for compositor-owned text delivery.
pub struct TextInsertionCommand {
    request: TextInsertionRequest,
    target: TextTargetGeneration,
    reply: std::sync::mpsc::SyncSender<TextInsertionOutcome>,
    cancelled: std::sync::Arc<std::sync::atomic::AtomicBool>,
}

impl TextInsertionCommand {
    /// Returns the validated text payload.
    pub fn request(&self) -> &TextInsertionRequest {
        &self.request
    }

    /// Returns the target token captured when the user selected the text.
    pub fn target(&self) -> TextTargetGeneration {
        self.target
    }

    /// Returns whether the Shell cancelled or abandoned this request.
    pub fn is_cancelled(&self) -> bool {
        self.cancelled.load(std::sync::atomic::Ordering::Acquire)
    }

    /// Completes the one-shot response without blocking the compositor.
    pub fn complete(self, outcome: TextInsertionOutcome) {
        let _ = self.reply.send(outcome);
    }
}

/// One-shot completion handle for a submitted text insertion.
pub struct TextInsertionResponse {
    receiver: std::sync::mpsc::Receiver<TextInsertionOutcome>,
    cancelled: std::sync::Arc<std::sync::atomic::AtomicBool>,
}

impl TextInsertionResponse {
    /// Retrieves a completed result without blocking the Shell event loop.
    pub fn try_recv(&self) -> Result<TextInsertionOutcome, std::sync::mpsc::TryRecvError> {
        self.receiver.try_recv()
    }

    /// Waits for the compositor result and marks timed-out requests cancelled.
    pub fn recv_timeout(
        &self,
        timeout: std::time::Duration,
    ) -> Result<TextInsertionOutcome, std::sync::mpsc::RecvTimeoutError> {
        match self.receiver.recv_timeout(timeout) {
            Err(error @ std::sync::mpsc::RecvTimeoutError::Timeout) => {
                self.cancelled
                    .store(true, std::sync::atomic::Ordering::Release);
                Err(error)
            }
            result => result,
        }
    }
}

impl Drop for TextInsertionResponse {
    fn drop(&mut self) {
        self.cancelled
            .store(true, std::sync::atomic::Ordering::Release);
    }
}

/// Shell-side capability for submitting bounded text insertion requests.
#[derive(Clone)]
pub struct TextInsertionController {
    sender: std::sync::mpsc::SyncSender<TextInsertionCommand>,
}

impl TextInsertionController {
    /// Queues a request and returns its one-shot completion handle.
    ///
    /// Admission never blocks. A full queue is reported as a transport failure
    /// so callers can retry or surface a deterministic failure.
    pub fn submit(
        &self,
        request: TextInsertionRequest,
        target: TextTargetGeneration,
    ) -> Result<TextInsertionResponse, TextInsertionOutcome> {
        let (reply, result) = std::sync::mpsc::sync_channel(1);
        let cancelled = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let command = TextInsertionCommand {
            request,
            target,
            reply,
            cancelled: std::sync::Arc::clone(&cancelled),
        };
        match self.sender.try_send(command) {
            Ok(()) => Ok(TextInsertionResponse {
                receiver: result,
                cancelled,
            }),
            Err(std::sync::mpsc::TrySendError::Full(_)) => {
                Err(TextInsertionOutcome::TransportFailure)
            }
            Err(std::sync::mpsc::TrySendError::Disconnected(_)) => {
                Err(TextInsertionOutcome::Unavailable)
            }
        }
    }
}

/// Compositor-side bounded inbox for text insertion requests.
pub struct TextInsertionReceiver {
    receiver: std::sync::mpsc::Receiver<TextInsertionCommand>,
}

impl TextInsertionReceiver {
    /// Retrieves one queued request without waiting on the compositor thread.
    pub fn try_recv(&self) -> Result<TextInsertionCommand, std::sync::mpsc::TryRecvError> {
        self.receiver.try_recv()
    }
}

/// Creates a bounded Shell-to-Compositor text insertion capability channel.
pub fn text_insertion_channel() -> (TextInsertionController, TextInsertionReceiver) {
    let (sender, receiver) = std::sync::mpsc::sync_channel(MAX_PENDING_TEXT_INSERTIONS);
    (
        TextInsertionController { sender },
        TextInsertionReceiver { receiver },
    )
}

/// Opaque identity for one compositor-observed text target.
///
/// Both generations must change when either the keyboard-focused surface or
/// the active text-input object changes. This token is a freshness check, not
/// an authorization credential: the compositor remains responsible for
/// validating it against the live Wayland state immediately before delivery.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TextTargetGeneration {
    keyboard_focus: u64,
    text_input: u64,
}

impl TextTargetGeneration {
    /// Creates a token from compositor-owned generation counters.
    ///
    /// Callers outside the compositor must treat the token as opaque.
    pub fn from_compositor(keyboard_focus: u64, text_input: u64) -> Self {
        Self {
            keyboard_focus,
            text_input,
        }
    }

    /// Returns whether this token still identifies the same target.
    pub fn matches(self, current: Self) -> bool {
        self == current
    }
}

#[cfg(test)]
mod tests {
    use super::{
        MAX_PENDING_TEXT_INSERTIONS, MAX_TEXT_INSERTION_BYTES, TextInputAvailability,
        TextInsertionError, TextInsertionOutcome, TextInsertionRequest, TextTargetGeneration,
        text_insertion_channel,
    };

    #[test]
    fn text_insertion_request_accepts_valid_unicode_text() {
        let request = TextInsertionRequest::new("Ciao 👋").expect("valid text");
        assert_eq!(request.text(), "Ciao 👋");
        assert_eq!(request.clone().into_text(), "Ciao 👋");
    }

    #[test]
    fn text_insertion_request_rejects_empty_oversized_and_nul_text() {
        assert_eq!(
            TextInsertionRequest::new(""),
            Err(TextInsertionError::Empty)
        );
        assert_eq!(
            TextInsertionRequest::new("a".repeat(MAX_TEXT_INSERTION_BYTES + 1)),
            Err(TextInsertionError::TooLarge)
        );
        assert_eq!(
            TextInsertionRequest::new("hello\0world"),
            Err(TextInsertionError::ContainsNul)
        );
    }

    #[test]
    fn text_target_generation_matches_only_the_same_focus_and_input_instance() {
        let target = TextTargetGeneration::from_compositor(7, 11);
        assert!(target.matches(TextTargetGeneration::from_compositor(7, 11)));
        assert!(!target.matches(TextTargetGeneration::from_compositor(8, 11)));
        assert!(!target.matches(TextTargetGeneration::from_compositor(7, 12)));
    }

    #[test]
    fn text_insertion_channel_delivers_target_and_one_shot_outcome() {
        let (controller, receiver) = text_insertion_channel();
        let target = TextTargetGeneration::from_compositor(4, 9);
        let response = controller
            .submit(TextInsertionRequest::new("Ciao 👋").unwrap(), target)
            .expect("request should be admitted");

        let command = receiver.try_recv().expect("queued request");
        assert_eq!(command.request().text(), "Ciao 👋");
        assert!(command.target().matches(target));
        command.complete(TextInsertionOutcome::Accepted);

        assert_eq!(
            response
                .recv_timeout(std::time::Duration::from_secs(1))
                .unwrap(),
            TextInsertionOutcome::Accepted
        );
    }

    #[test]
    fn dropping_text_insertion_response_marks_queued_request_cancelled() {
        let (controller, receiver) = text_insertion_channel();
        let target = TextTargetGeneration::from_compositor(2, 3);
        let response = controller
            .submit(TextInsertionRequest::new("x").unwrap(), target)
            .expect("request should be admitted");
        drop(response);

        let command = receiver.try_recv().expect("queued request");
        assert!(command.is_cancelled());
    }

    #[test]
    fn text_insertion_response_timeout_marks_request_cancelled() {
        let (controller, receiver) = text_insertion_channel();
        let target = TextTargetGeneration::from_compositor(5, 8);
        let response = controller
            .submit(TextInsertionRequest::new("x").unwrap(), target)
            .expect("request should be admitted");

        assert!(matches!(
            response.recv_timeout(std::time::Duration::from_nanos(1)),
            Err(std::sync::mpsc::RecvTimeoutError::Timeout)
        ));

        let command = receiver.try_recv().expect("queued request");
        assert!(command.is_cancelled());
    }

    #[test]
    fn text_insertion_channel_rejects_overflow_without_blocking() {
        let (controller, receiver) = text_insertion_channel();
        let target = TextTargetGeneration::from_compositor(1, 1);
        let mut responses = Vec::new();

        for _ in 0..MAX_PENDING_TEXT_INSERTIONS {
            responses.push(
                controller
                    .submit(TextInsertionRequest::new("x").unwrap(), target)
                    .expect("request within capacity"),
            );
        }

        assert!(matches!(
            controller.submit(TextInsertionRequest::new("x").unwrap(), target),
            Err(TextInsertionOutcome::TransportFailure)
        ));

        drop(receiver);
        assert!(matches!(
            controller.submit(TextInsertionRequest::new("x").unwrap(), target),
            Err(TextInsertionOutcome::Unavailable)
        ));
        drop(responses);
    }

    #[test]
    fn text_input_states_and_delivery_outcomes_are_explicit() {
        assert_eq!(
            TextInputAvailability::default(),
            TextInputAvailability::Unavailable
        );
        assert_ne!(
            TextInputAvailability::Inactive,
            TextInputAvailability::Active
        );
        assert_ne!(
            TextInsertionOutcome::StaleTarget,
            TextInsertionOutcome::Accepted
        );
    }
}
