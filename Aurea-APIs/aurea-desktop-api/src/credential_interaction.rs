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

use std::fmt;
use zeroize::Zeroize;

/// Maximum accepted UTF-8 bytes in one interactive secret.
pub const MAX_SECRET_INPUT_BYTES: usize = 256;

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
        if self.message.as_ref().is_some_and(|value| {
            value.len() > 512 || value.chars().any(char::is_control)
        }) {
            return false;
        }
        match self.input_kind {
            SecretInputKind::Password { max_bytes } => (1..=MAX_SECRET_INPUT_BYTES as u16).contains(&max_bytes),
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
                !value.is_empty() && value.len() <= max_bytes as usize && !value.contains('\0')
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


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bluetooth_pin_is_printable_ascii_and_bounded() {
        assert!(SecretInput::new("1234".to_owned(), SecretInputKind::BluetoothPin).is_some());
        assert!(SecretInput::new("".to_owned(), SecretInputKind::BluetoothPin).is_none());
        assert!(SecretInput::new("12345678901234567".to_owned(), SecretInputKind::BluetoothPin).is_none());
        assert!(SecretInput::new("pin with space".to_owned(), SecretInputKind::BluetoothPin).is_none());
        assert!(SecretInput::new("pïn".to_owned(), SecretInputKind::BluetoothPin).is_none());
    }

    #[test]
    fn numeric_passkey_requires_exact_ascii_digits_and_preserves_leading_zeroes() {
        let input = SecretInput::new(
            "001234".to_owned(),
            SecretInputKind::NumericCode { digits: 6 },
        ).expect("six digit passkey");
        assert_eq!(input.numeric_value(), Some(1234));
        assert!(SecretInput::new(
            "12345".to_owned(),
            SecretInputKind::NumericCode { digits: 6 },
        ).is_none());
        assert!(SecretInput::new(
            "12a456".to_owned(),
            SecretInputKind::NumericCode { digits: 6 },
        ).is_none());
    }

    #[test]
    fn secret_debug_output_never_contains_the_value() {
        let input = SecretInput::new(
            "654321".to_owned(),
            SecretInputKind::NumericCode { digits: 6 },
        ).expect("valid passkey");
        let debug = format!("{input:?}");
        assert_eq!(debug, "SecretInput([REDACTED])");
        assert!(!debug.contains("654321"));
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
