// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — authenticated Aurea Intelligence host identity
// Copyright (C) 2026 Alessandro Ceccarelli

//! Type-level boundary for the OS-authenticated Aurea Intelligence host.
//!
//! This type is not a credential and cannot authenticate a process by itself.
//! A future trusted IPC adapter may construct it only after verifying the
//! kernel-reported peer credentials, service identity, SELinux domain and
//! active user session. Provider adapters and ordinary application code must
//! never be able to construct or deserialize this identity.

/// Opaque identity for one OS-verified Aurea Intelligence Host instance.
///
/// The instance identifier is an OS-generated correlation value, not a
/// bearer secret. Possessing or copying it grants no authority. Authorization
/// still requires transport peer verification and a live broker grant for
/// every requested operation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuthenticatedAureaIntelligenceHost {
    session_id: String,
    service_instance_id: [u8; 16],
}

impl AuthenticatedAureaIntelligenceHost {
    /// Creates an identity only after a trusted transport adapter has
    /// authenticated the dedicated system service and bound it to a session.
    ///
    /// Crate visibility prevents external applications and provider crates
    /// from manufacturing this context. This constructor does not perform OS
    /// authentication; its caller must already have verified the peer.
    pub(crate) fn from_verified_transport(
        session_id: String,
        service_instance_id: [u8; 16],
    ) -> Option<Self> {
        if session_id.trim().is_empty() || service_instance_id.iter().all(|byte| *byte == 0) {
            return None;
        }

        Some(Self {
            session_id,
            service_instance_id,
        })
    }

    /// Returns the authenticated user-session identifier.
    pub fn session_id(&self) -> &str {
        &self.session_id
    }

    /// Returns the OS-generated identifier for this running host instance.
    ///
    /// This value is for correlation and revocation bookkeeping only. It is
    /// never accepted as proof of identity or authorization.
    pub fn service_instance_id(&self) -> &[u8; 16] {
        &self.service_instance_id
    }
}
