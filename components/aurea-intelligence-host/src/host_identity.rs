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
    #[allow(dead_code)] // Reserved for the trusted IPC adapter, not yet wired.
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

/// Kernel- and bus-derived credentials for a unique local IPC peer.
///
/// Implementations must obtain these values from the trusted bus daemon and
/// operating system, never from method arguments or provider payloads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AureaIntelligencePeerCredentials {
    pub user_id: u32,
    pub process_id: u32,
    pub process_start_time_ticks: u64,
    pub session_id: String,
    pub security_context: String,
}

/// OS-verified identity of the dedicated Aurea Intelligence system service.
///
/// This value may be produced only by the trusted host verifier after checking
/// the process instance, service-manager unit/cgroup, SELinux domain and
/// active session. It is not a client-provided assertion.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerifiedAureaIntelligenceService {
    pub session_id: String,
    pub service_instance_id: [u8; 16],
}

/// Fail-closed errors during Aurea Intelligence host authentication.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AureaIntelligenceIdentityError {
    InvalidBusSender,
    PeerUnavailable,
    CredentialsUnavailable,
    ProcessExited,
    ProcessInstanceChanged,
    WrongServiceIdentity,
    WrongSecurityDomain,
    SessionUnavailable,
    SessionMismatch,
}

/// Reads peer credentials for the unique sender taken from a received
/// D-Bus message. The implementation must query the bus daemon, not trust
/// values supplied by the remote peer.
pub trait AureaIntelligencePeerCredentialProvider: Send + Sync {
    fn credentials_for_sender(
        &self,
        unique_sender: &str,
    ) -> Result<AureaIntelligencePeerCredentials, AureaIntelligenceIdentityError>;
}

/// Verifies that credentials identify the OS-managed Aurea Intelligence Host.
///
/// A production implementation must verify PID lifetime (pidfd/start time),
/// the dedicated systemd service instance and cgroup, the expected SELinux
/// security domain, UID/session ownership and service-manager state. UID/PID
/// or SELinux context alone is not a sufficient identity.
pub trait AureaIntelligenceHostVerifier: Send + Sync {
    fn verify_host(
        &self,
        credentials: &AureaIntelligencePeerCredentials,
    ) -> Result<VerifiedAureaIntelligenceService, AureaIntelligenceIdentityError>;
}

/// Resolves a D-Bus message sender to the unique authenticated Aurea
/// Intelligence Host identity. Construction and invocation are crate-private:
/// ordinary applications and external SDK consumers cannot supply a fake
/// credential provider/verifier to mint an authenticated context. The trusted
/// OS adapter must live in this crate's privileged runtime boundary; if it is
/// split into another crate, the identity type and resolver must move with that
/// trusted service rather than exposing a public constructor here.
#[allow(dead_code)] // The trusted IPC adapter is a later integration step.
pub struct AuthenticatedAureaIntelligenceHostResolver {
    credentials: Box<dyn AureaIntelligencePeerCredentialProvider>,
    verifier: Box<dyn AureaIntelligenceHostVerifier>,
}

#[allow(dead_code)] // Keep the private verifier boundary until its bus adapter lands.
impl AuthenticatedAureaIntelligenceHostResolver {
    pub(crate) fn new(
        credentials: Box<dyn AureaIntelligencePeerCredentialProvider>,
        verifier: Box<dyn AureaIntelligenceHostVerifier>,
    ) -> Self {
        Self {
            credentials,
            verifier,
        }
    }

    /// Authenticates a peer using the unique sender extracted from the
    /// incoming D-Bus message. Never pass a sender supplied as a method
    /// parameter by the application itself.
    pub(crate) fn resolve(
        &self,
        message_sender: &str,
        expected_session_id: &str,
    ) -> Result<AuthenticatedAureaIntelligenceHost, AureaIntelligenceIdentityError> {
        if !is_valid_unique_sender(message_sender) {
            return Err(AureaIntelligenceIdentityError::InvalidBusSender);
        }
        if expected_session_id.trim().is_empty()
            || expected_session_id.len() > 128
            || expected_session_id.chars().any(char::is_control)
        {
            return Err(AureaIntelligenceIdentityError::SessionUnavailable);
        }

        let credentials = self.credentials.credentials_for_sender(message_sender)?;
        if credentials.user_id == 0
            || credentials.process_id == 0
            || credentials.process_start_time_ticks == 0
        {
            return Err(AureaIntelligenceIdentityError::ProcessExited);
        }
        if credentials.session_id != expected_session_id {
            return Err(AureaIntelligenceIdentityError::SessionMismatch);
        }
        if credentials.security_context.trim().is_empty() {
            return Err(AureaIntelligenceIdentityError::WrongSecurityDomain);
        }

        let verified = self.verifier.verify_host(&credentials)?;
        if verified.session_id != expected_session_id {
            return Err(AureaIntelligenceIdentityError::SessionMismatch);
        }

        AuthenticatedAureaIntelligenceHost::from_verified_transport(
            verified.session_id,
            verified.service_instance_id,
        )
        .ok_or(AureaIntelligenceIdentityError::WrongServiceIdentity)
    }
}

/// Validates the D-Bus unique-name syntax without treating the name as proof
/// of identity. Actual identity always comes from trusted peer credentials.
#[allow(dead_code)] // Used by the future trusted D-Bus ingress adapter.
fn is_valid_unique_sender(sender: &str) -> bool {
    sender.len() <= 255
        && sender.starts_with(':')
        && sender.len() > 1
        && sender[1..].split('.').all(|part| {
            !part.is_empty()
                && part
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_')
        })
}
