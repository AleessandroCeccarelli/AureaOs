// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

//! Shared contracts for system-mediated secret entry.
//!
//! The request/presentation boundary contains metadata only. User-entered
//! values are represented by `SecretInput`, which is deliberately not
//! serializable, cloneable or printable. Concrete IPC providers must bind
//! each response to the authenticated requesting service and request ID.

use std::{
    fmt,
    time::{Duration, Instant},
};
use zeroize::Zeroize;

/// Maximum accepted UTF-8 bytes in one interactive secret.
pub const MAX_SECRET_INPUT_BYTES: usize = 256;
const SECRET_INPUT_TIMEOUT: Duration = Duration::from_secs(75);

/// Opaque identifier for one interactive secret request.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct SecretRequestId(String);

impl SecretRequestId {
    pub fn new(value: impl Into<String>) -> Option<Self> {
        let value = value.into();
        (!value.trim().is_empty() && value.len() <= 128).then_some(Self(value))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for SecretRequestId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("SecretRequestId([OPAQUE])")
    }
}

/// System service requesting a user-entered secret.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SecretPurpose {
    WifiPassword,
    BluetoothPin,
    BluetoothPasskey,
    VpnPassword,
    SystemAuthentication,
    Other,
}

/// Input constraints selected by the trusted service adapter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SecretInputKind {
    /// UTF-8 password/passphrase with bounded length.
    Password { max_bytes: u16 },
    /// Numeric Bluetooth passkey, normally exactly six digits.
    NumericCode { digits: u8 },
    /// Legacy Bluetooth PIN; printable ASCII, bounded to 16 bytes.
    BluetoothPin,
}

/// Non-secret metadata for the system-owned credential dialog.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SecretRequestPresentation {
    pub id: SecretRequestId,
    pub purpose: SecretPurpose,
    pub title: String,
    pub message: Option<String>,
    pub service_label: String,
    pub input_kind: SecretInputKind,
    pub allow_reveal: bool,
}

impl SecretRequestPresentation {
    pub fn validate(&self) -> bool {
        let bounded = |value: &str, max: usize| {
            !value.trim().is_empty() && value.len() <= max && !value.chars().any(char::is_control)
        };
        if !bounded(&self.title, 160) || !bounded(&self.service_label, 96) {
            return false;
        }
        if self
            .message
            .as_ref()
            .is_some_and(|value| value.len() > 512 || value.chars().any(char::is_control))
        {
            return false;
        }
        match self.input_kind {
            SecretInputKind::Password { max_bytes } => {
                (1..=MAX_SECRET_INPUT_BYTES as u16).contains(&max_bytes)
            }
            SecretInputKind::NumericCode { digits } => (1..=8).contains(&digits),
            SecretInputKind::BluetoothPin => true,
        }
    }
}

/// Owned secret returned by a trusted system input surface.
///
/// It cannot be cloned, formatted or serialized. The only raw-value transfer is
/// the explicit one-way `into_inner` operation at a trusted service boundary.
/// Drop clears its backing allocation on a best-effort basis.
pub struct SecretInput {
    value: String,
    kind: SecretInputKind,
}

impl SecretInput {
    pub fn new(value: String, kind: SecretInputKind) -> Option<Self> {
        let valid = match kind {
            SecretInputKind::Password { max_bytes } => {
                !value.is_empty()
                    && value.len() <= max_bytes as usize
                    && !value.chars().any(char::is_control)
            }
            SecretInputKind::NumericCode { digits } => {
                value.len() == digits as usize && value.bytes().all(|byte| byte.is_ascii_digit())
            }
            SecretInputKind::BluetoothPin => {
                (1..=16).contains(&value.len())
                    && value.is_ascii()
                    && value.bytes().all(|byte| byte.is_ascii_graphic())
            }
        };
        if valid {
            Some(Self { value, kind })
        } else {
            let mut rejected = value;
            rejected.zeroize();
            None
        }
    }

    /// Returns the validated input class without exposing its contents.
    pub fn kind(&self) -> SecretInputKind {
        self.kind
    }

    /// Parses a validated numeric code without exposing its backing text.
    pub fn numeric_value(&self) -> Option<u32> {
        if !matches!(self.kind, SecretInputKind::NumericCode { .. }) {
            return None;
        }
        self.value.parse().ok()
    }

    /// Transfers the secret to the trusted service adapter at the final
    /// protocol boundary. Callers must not log or persist the returned value.
    pub fn into_inner(mut self) -> String {
        std::mem::take(&mut self.value)
    }
}

impl Drop for SecretInput {
    fn drop(&mut self) {
        self.value.zeroize();
    }
}

impl fmt::Debug for SecretInput {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("SecretInput([REDACTED])")
    }
}

/// User's response to a system-owned secret prompt.
#[derive(Debug)]
pub enum SecretRequestResponse {
    Submitted(SecretInput),
    Cancelled,
    TimedOut,
}

/// Errors returned by the trusted credential interaction boundary.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SecretRequestError {
    Unavailable,
    AccessDenied,
    InvalidRequest,
    QueueFull,
    Expired,
    Cancelled,
}

/// Redacted, render-safe view of an active system credential request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SecretInputSnapshot {
    pub request: SecretRequestPresentation,
    pub entered_bytes: usize,
}

/// Shared compositor-owned input surface state.
///
/// The secret itself stays in a fixed-size, zeroized buffer. Snapshots expose
/// metadata and length only; the raw contents can leave this controller only
/// as a validated, one-shot SecretInput response.
#[derive(Clone, Default)]
pub struct SecretInputController {
    inner: std::sync::Arc<std::sync::Mutex<SecretInputState>>,
}

struct SecretInputState {
    request: Option<SecretRequestPresentation>,
    buffer: [u8; MAX_SECRET_INPUT_BYTES],
    len: usize,
    response: Option<(SecretRequestId, SecretRequestResponse)>,
    deadline: Option<Instant>,
}

impl Default for SecretInputState {
    fn default() -> Self {
        Self {
            request: None,
            buffer: [0; MAX_SECRET_INPUT_BYTES],
            len: 0,
            response: None,
            deadline: None,
        }
    }
}

impl Drop for SecretInputState {
    fn drop(&mut self) {
        self.buffer.zeroize();
        self.len = 0;
    }
}

impl SecretInputController {
    pub fn set_request(
        &self,
        request: SecretRequestPresentation,
    ) -> Result<(), SecretRequestError> {
        if !request.validate() {
            return Err(SecretRequestError::InvalidRequest);
        }
        let mut state = self
            .inner
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if state
            .request
            .as_ref()
            .is_some_and(|active| active.id == request.id)
        {
            return Ok(());
        }
        state.buffer.zeroize();
        state.len = 0;
        state.response = None;
        state.request = Some(request);
        state.deadline = Some(Instant::now() + SECRET_INPUT_TIMEOUT);
        Ok(())
    }

    pub fn snapshot(&self) -> Option<SecretInputSnapshot> {
        let state = self
            .inner
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        Some(SecretInputSnapshot {
            request: state.request.clone()?,
            entered_bytes: state.len,
        })
    }

    pub fn active_request_id(&self) -> Option<SecretRequestId> {
        self.inner
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .request
            .as_ref()
            .map(|request| request.id.clone())
    }

    pub fn is_active(&self) -> bool {
        self.inner
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .request
            .is_some()
    }

    /// Appends one printable character after enforcing the request's input policy.
    pub fn push_character(&self, character: char) -> bool {
        let mut state = self
            .inner
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let Some(request) = state.request.as_ref() else {
            return false;
        };
        let mut encoded = [0_u8; 4];
        let bytes = character.encode_utf8(&mut encoded).as_bytes();
        let valid = match request.input_kind {
            SecretInputKind::NumericCode { .. } => character.is_ascii_digit(),
            SecretInputKind::BluetoothPin => character.is_ascii_graphic(),
            SecretInputKind::Password { .. } => !character.is_control() && character != '\0',
        };
        let max_bytes = match request.input_kind {
            SecretInputKind::Password { max_bytes } => max_bytes as usize,
            SecretInputKind::NumericCode { digits } => digits as usize,
            SecretInputKind::BluetoothPin => 16,
        };
        if !valid
            || state.len.saturating_add(bytes.len()) > max_bytes
            || state.len.saturating_add(bytes.len()) > MAX_SECRET_INPUT_BYTES
        {
            return false;
        }
        let start = state.len;
        state.buffer[start..start + bytes.len()].copy_from_slice(bytes);
        state.len += bytes.len();
        true
    }

    pub fn backspace(&self) -> bool {
        let mut state = self
            .inner
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if state.request.is_none() || state.len == 0 {
            return false;
        }
        let mut start = state.len - 1;
        while start > 0 && state.buffer[start] & 0b1100_0000 == 0b1000_0000 {
            start -= 1;
        }
        let end = state.len;
        state.buffer[start..end].zeroize();
        state.len = start;
        true
    }

    pub fn clear(&self) {
        let mut state = self
            .inner
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        state.buffer.zeroize();
        state.len = 0;
    }

    /// Validates and queues the one-shot response for the Shell broker consumer.
    pub fn submit(&self) -> Result<(), SecretRequestError> {
        let mut state = self
            .inner
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if state.response.is_some() {
            return Err(SecretRequestError::Unavailable);
        }
        let request = state
            .request
            .as_ref()
            .ok_or(SecretRequestError::Unavailable)?;
        let mut value = String::from_utf8(state.buffer[..state.len].to_vec())
            .map_err(|_| SecretRequestError::InvalidRequest)?;
        let Some(secret) = SecretInput::new(std::mem::take(&mut value), request.input_kind) else {
            value.zeroize();
            return Err(SecretRequestError::InvalidRequest);
        };
        let request_id = request.id.clone();
        state.buffer.zeroize();
        state.len = 0;
        state.response = Some((request_id, SecretRequestResponse::Submitted(secret)));
        state.deadline = None;
        Ok(())
    }

    pub fn cancel(&self) {
        let mut state = self
            .inner
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(request) = state.request.as_ref() {
            if state.response.is_none() {
                state.response = Some((request.id.clone(), SecretRequestResponse::Cancelled));
                state.deadline = None;
            }
        }
        state.buffer.zeroize();
        state.len = 0;
    }

    /// Converts an expired credential request into a one-shot cancellation.
    /// The timeout is shorter than the BlueZ broker deadline so the Shell can
    /// answer Agent1 before the provider itself times out.
    pub fn expire(&self) -> bool {
        let mut state = self
            .inner
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let expired = state.request.is_some()
            && state.response.is_none()
            && state
                .deadline
                .is_some_and(|deadline| Instant::now() >= deadline);
        if expired {
            if let Some(request) = state.request.as_ref() {
                state.response = Some((request.id.clone(), SecretRequestResponse::TimedOut));
            }
            state.deadline = None;
            state.buffer.zeroize();
            state.len = 0;
        }
        expired
    }

    pub fn take_response(&self) -> Option<(SecretRequestId, SecretRequestResponse)> {
        let mut state = self
            .inner
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let response = state.response.take();
        if response.is_some() {
            state.request = None;
            state.deadline = None;
            state.buffer.zeroize();
            state.len = 0;
        }
        response
    }

    /// Clears the active request and any unconsumed secret on peer removal,
    /// BlueZ cancellation, timeout or session shutdown.
    pub fn discard(&self) {
        let mut state = self
            .inner
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        state.request = None;
        state.response = None;
        state.deadline = None;
        state.buffer.zeroize();
        state.len = 0;
    }
}

impl fmt::Debug for SecretInputController {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SecretInputController")
            .field("active", &self.is_active())
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bluetooth_pin_is_printable_ascii_and_bounded() {
        assert!(SecretInput::new("1234".to_owned(), SecretInputKind::BluetoothPin).is_some());
        assert!(SecretInput::new("".to_owned(), SecretInputKind::BluetoothPin).is_none());
        assert!(
            SecretInput::new(
                "12345678901234567".to_owned(),
                SecretInputKind::BluetoothPin
            )
            .is_none()
        );
        assert!(
            SecretInput::new("pin with space".to_owned(), SecretInputKind::BluetoothPin).is_none()
        );
        assert!(SecretInput::new("pïn".to_owned(), SecretInputKind::BluetoothPin).is_none());
    }

    #[test]
    fn generic_password_rejects_control_characters_and_oversized_values() {
        assert!(
            SecretInput::new(
                "correct horse".to_owned(),
                SecretInputKind::Password { max_bytes: 32 },
            )
            .is_some()
        );
        assert!(
            SecretInput::new(
                "line\nbreak".to_owned(),
                SecretInputKind::Password { max_bytes: 32 },
            )
            .is_none()
        );
        assert!(
            SecretInput::new(
                "too long".to_owned(),
                SecretInputKind::Password { max_bytes: 4 },
            )
            .is_none()
        );
    }

    #[test]
    fn numeric_passkey_requires_exact_ascii_digits_and_preserves_leading_zeroes() {
        let input = SecretInput::new(
            "001234".to_owned(),
            SecretInputKind::NumericCode { digits: 6 },
        )
        .expect("six digit passkey");
        assert_eq!(input.numeric_value(), Some(1234));
        assert!(
            SecretInput::new(
                "12345".to_owned(),
                SecretInputKind::NumericCode { digits: 6 },
            )
            .is_none()
        );
        assert!(
            SecretInput::new(
                "12a456".to_owned(),
                SecretInputKind::NumericCode { digits: 6 },
            )
            .is_none()
        );
    }

    #[test]
    fn secret_debug_output_never_contains_the_value() {
        let input = SecretInput::new(
            "654321".to_owned(),
            SecretInputKind::NumericCode { digits: 6 },
        )
        .expect("valid passkey");
        let debug = format!("{input:?}");
        assert_eq!(debug, "SecretInput([REDACTED])");
        assert!(!debug.contains("654321"));
    }

    #[test]
    fn secure_input_controller_snapshot_never_contains_entered_secret() {
        let controller = SecretInputController::default();
        let request = SecretRequestPresentation {
            id: SecretRequestId::new("bluetooth:42").unwrap(),
            purpose: SecretPurpose::BluetoothPasskey,
            title: "Enter passkey".to_owned(),
            message: None,
            service_label: "Bluetooth".to_owned(),
            input_kind: SecretInputKind::NumericCode { digits: 6 },
            allow_reveal: false,
        };
        controller.set_request(request).unwrap();
        for character in "012345".chars() {
            assert!(controller.push_character(character));
        }
        let snapshot = controller.snapshot().unwrap();
        assert_eq!(snapshot.entered_bytes, 6);
        assert!(!format!("{snapshot:?}").contains("012345"));
        assert!(controller.submit().is_ok());
        let (_, response) = controller.take_response().unwrap();
        let SecretRequestResponse::Submitted(secret) = response else {
            panic!("expected submitted secret");
        };
        assert_eq!(secret.numeric_value(), Some(12345));
        assert!(controller.take_response().is_none());
    }

    #[test]
    fn secure_input_controller_rejects_non_numeric_passkey_characters() {
        let controller = SecretInputController::default();
        controller
            .set_request(SecretRequestPresentation {
                id: SecretRequestId::new("bluetooth:43").unwrap(),
                purpose: SecretPurpose::BluetoothPasskey,
                title: "Enter passkey".to_owned(),
                message: None,
                service_label: "Bluetooth".to_owned(),
                input_kind: SecretInputKind::NumericCode { digits: 6 },
                allow_reveal: false,
            })
            .unwrap();
        assert!(!controller.push_character('x'));
        assert!(controller.push_character('1'));
        assert!(controller.backspace());
        assert_eq!(controller.snapshot().unwrap().entered_bytes, 0);
        controller.cancel();
        assert!(matches!(
            controller.take_response().unwrap().1,
            SecretRequestResponse::Cancelled
        ));
        assert!(!controller.is_active());
    }

    #[test]
    fn bluetooth_secret_request_metadata_is_validated() {
        let request = SecretRequestPresentation {
            id: SecretRequestId::new("bluetooth-pairing-1").expect("request id"),
            purpose: SecretPurpose::BluetoothPasskey,
            title: "Pair Bluetooth device".to_owned(),
            message: Some("Enter the six-digit code shown by the device.".to_owned()),
            service_label: "Bluetooth".to_owned(),
            input_kind: SecretInputKind::NumericCode { digits: 6 },
            allow_reveal: false,
        };
        assert!(request.validate());
    }
}
