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
        Self { keyboard_focus, text_input }
    }

    /// Returns whether this token still identifies the same target.
    pub fn matches(self, current: Self) -> bool {
        self == current
    }
}

#[cfg(test)]
mod tests {
    use super::{
        MAX_TEXT_INSERTION_BYTES, TextInputAvailability, TextInsertionError,
        TextInsertionOutcome, TextInsertionRequest, TextTargetGeneration,
    };

    #[test]
    fn text_insertion_request_accepts_valid_unicode_text() {
        let request = TextInsertionRequest::new("Ciao 👋").expect("valid text");
        assert_eq!(request.text(), "Ciao 👋");
        assert_eq!(request.clone().into_text(), "Ciao 👋");
    }

    #[test]
    fn text_insertion_request_rejects_empty_oversized_and_nul_text() {
        assert_eq!(TextInsertionRequest::new(""), Err(TextInsertionError::Empty));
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
    fn text_input_states_and_delivery_outcomes_are_explicit() {
        assert_eq!(TextInputAvailability::default(), TextInputAvailability::Unavailable);
        assert_ne!(TextInputAvailability::Inactive, TextInputAvailability::Active);
        assert_ne!(TextInsertionOutcome::StaleTarget, TextInsertionOutcome::Accepted);
    }
}
