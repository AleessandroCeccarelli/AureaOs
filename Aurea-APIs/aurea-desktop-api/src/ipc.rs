// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — common application IPC contracts
// Copyright (C) 2026 Alessandro Ceccarelli

//! Transport-independent contracts shared by AureaOS application services.
//!
//! The selected application transport is the D-Bus user session bus. This
//! module deliberately contains no D-Bus connection, object, proxy or runtime
//! implementation: service adapters map these stable contracts to D-Bus.
//! Authentication and authorization remain separate responsibilities.

use std::num::NonZeroU128;
use std::time::Duration;

/// Current major/minor version of the common IPC contract.
pub const IPC_PROTOCOL_VERSION: IpcProtocolVersion = IpcProtocolVersion { major: 1, minor: 0 };

/// Default upper bound for one application method call.
pub const DEFAULT_CALL_TIMEOUT: Duration = Duration::from_secs(10);

/// Largest timeout an application may request from a service adapter.
pub const MAX_CALL_TIMEOUT: Duration = Duration::from_secs(60);

/// Maximum number of concurrently executing calls for one application.
pub const MAX_IN_FLIGHT_CALLS_PER_APPLICATION: usize = 32;

/// Maximum number of queued calls for one application.
pub const MAX_QUEUED_CALLS_PER_APPLICATION: usize = 32;

/// Maximum encoded input accepted by a single application method.
pub const MAX_REQUEST_BYTES: usize = 1024 * 1024;

/// Maximum encoded output returned by a single application method.
pub const MAX_RESPONSE_BYTES: usize = 1024 * 1024;

/// Maximum encoded payload emitted in one application signal.
pub const MAX_SIGNAL_BYTES: usize = 256 * 1024;

/// Version of the common AureaOS application IPC contract.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct IpcProtocolVersion {
    pub major: u16,
    pub minor: u16,
}

impl IpcProtocolVersion {
    /// Returns true when this implementation can serve a client using
    /// requested. Minor versions are backward-compatible additions: a
    /// server must be at least as new as the client within the same major.
    pub const fn supports(self, requested: Self) -> bool {
        self.major == requested.major && self.minor >= requested.minor
    }
}

/// Opaque request correlation identifier.
///
/// This value is not an authentication token, permission grant or bearer
/// credential. Services must still bind requests to the authenticated
/// transport peer and enforce ownership on every operation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct IpcRequestId(NonZeroU128);

impl IpcRequestId {
    /// Creates an identifier from a non-zero value supplied by a trusted
    /// client adapter. Zero is reserved as invalid.
    pub const fn new(value: u128) -> Option<Self> {
        match NonZeroU128::new(value) {
            Some(value) => Some(Self(value)),
            None => None,
        }
    }

    pub const fn get(self) -> u128 {
        self.0.get()
    }
}

/// Stable error categories shared by application service adapters.
///
/// The D-Bus adapter maps these variants to the corresponding
/// org.aureaos.Error.* names. Error details must not disclose secrets,
/// credentials or another application's private identity.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum IpcErrorCode {
    AccessDenied,
    InvalidRequest,
    NotFound,
    NotAvailable,
    RateLimited,
    UserCancelled,
    IncompatibleVersion,
    TimedOut,
    Cancelled,
}

impl IpcErrorCode {
    pub const fn dbus_name(self) -> &'static str {
        match self {
            Self::AccessDenied => "org.aureaos.Error.AccessDenied",
            Self::InvalidRequest => "org.aureaos.Error.InvalidRequest",
            Self::NotFound => "org.aureaos.Error.NotFound",
            Self::NotAvailable => "org.aureaos.Error.NotAvailable",
            Self::RateLimited => "org.aureaos.Error.RateLimited",
            Self::UserCancelled => "org.aureaos.Error.UserCancelled",
            Self::IncompatibleVersion => "org.aureaos.Error.IncompatibleVersion",
            Self::TimedOut => "org.aureaos.Error.TimedOut",
            Self::Cancelled => "org.aureaos.Error.Cancelled",
        }
    }
}

/// Validates a client-requested timeout against common IPC policy.
pub const fn validate_call_timeout(timeout: Duration) -> Result<(), IpcErrorCode> {
    if timeout.is_zero()
        || timeout.as_secs() > MAX_CALL_TIMEOUT.as_secs()
        || (timeout.as_secs() == MAX_CALL_TIMEOUT.as_secs() && timeout.subsec_nanos() != 0)
    {
        return Err(IpcErrorCode::InvalidRequest);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_same_major_older_or_equal_minor_versions() {
        assert!(IPC_PROTOCOL_VERSION.supports(IpcProtocolVersion { major: 1, minor: 0 }));
        assert!(
            IpcProtocolVersion { major: 1, minor: 3 }
                .supports(IpcProtocolVersion { major: 1, minor: 2 })
        );
    }

    #[test]
    fn rejects_newer_minor_and_different_major_versions() {
        assert!(!IPC_PROTOCOL_VERSION.supports(IpcProtocolVersion { major: 1, minor: 1 }));
        assert!(!IPC_PROTOCOL_VERSION.supports(IpcProtocolVersion { major: 2, minor: 0 }));
    }

    #[test]
    fn request_ids_must_be_nonzero() {
        assert!(IpcRequestId::new(0).is_none());
        assert_eq!(IpcRequestId::new(42).unwrap().get(), 42);
    }

    #[test]
    fn timeout_policy_rejects_zero_and_values_above_the_ceiling() {
        assert_eq!(
            validate_call_timeout(Duration::ZERO),
            Err(IpcErrorCode::InvalidRequest)
        );
        assert_eq!(
            validate_call_timeout(Duration::from_secs(61)),
            Err(IpcErrorCode::InvalidRequest)
        );
        assert_eq!(
            validate_call_timeout(Duration::from_millis(60_001)),
            Err(IpcErrorCode::InvalidRequest)
        );
        assert_eq!(validate_call_timeout(DEFAULT_CALL_TIMEOUT), Ok(()));
        assert_eq!(validate_call_timeout(MAX_CALL_TIMEOUT), Ok(()));
    }

    #[test]
    fn error_names_are_stable_and_namespaced() {
        assert_eq!(
            IpcErrorCode::AccessDenied.dbus_name(),
            "org.aureaos.Error.AccessDenied"
        );
        assert_eq!(
            IpcErrorCode::IncompatibleVersion.dbus_name(),
            "org.aureaos.Error.IncompatibleVersion"
        );
    }

    #[test]
    fn resource_limits_are_nonzero_and_ordered() {
        assert!(MAX_IN_FLIGHT_CALLS_PER_APPLICATION > 0);
        assert!(MAX_QUEUED_CALLS_PER_APPLICATION > 0);
        assert!(MAX_REQUEST_BYTES > 0);
        assert!(MAX_RESPONSE_BYTES > 0);
        assert!(MAX_SIGNAL_BYTES > 0);
        assert!(MAX_SIGNAL_BYTES <= MAX_REQUEST_BYTES);
    }
}
