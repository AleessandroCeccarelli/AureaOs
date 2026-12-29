// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop composition
// Copyright (C) 2026 Alessandro Ceccarelli

//! Owner-thread contract implemented by domains that own Session-backed resources.

use super::participants::{
    SessionParticipantKey, SessionQuiescenceOutcome,
};

/// Operation requested by the composition-owned Session coordinator.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SessionParticipantOperation {
    Quiesce,
    Reactivate,
}

/// A participant owns the resources it operates on. The coordinator owns only
/// the ordering and validation of the returned evidence.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct SessionParticipantOperationError {
    pub(crate) operation: SessionParticipantOperation,
    pub(crate) diagnostic: String,
}

impl std::fmt::Display for SessionParticipantOperationError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:?} failed: {}", self.operation, self.diagnostic)
    }
}

impl std::error::Error for SessionParticipantOperationError {}

/// Owner-thread interface for a Session-bound domain participant.
///
/// Implementations must validate the exact key before touching resources.
/// Quiesce must stop new work and reach a domain-defined safe point without
/// retiring the participant's registration or destroying resources required
/// for a supported resume path. Reactivate must reacquire or revalidate every
/// backend resource; it must never treat an old descriptor as valid merely
/// because the seat emitted Enable.
///
/// Returning an error means the participant is Blocked, not Quiesced. The
/// coordinator must preserve the owner and must not acknowledge Pause.
pub(crate) trait SessionParticipant {
    fn key(&self) -> SessionParticipantKey;

    fn quiesce(
        &mut self,
        key: SessionParticipantKey,
    ) -> Result<SessionQuiescenceOutcome, SessionParticipantOperationError>;

    fn reactivate(
        &mut self,
        key: SessionParticipantKey,
    ) -> Result<SessionQuiescenceOutcome, SessionParticipantOperationError>;
}
