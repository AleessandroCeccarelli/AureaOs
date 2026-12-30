// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop composition
// Copyright (C) 2026 Alessandro Ceccarelli

//! Applies Session transitions to the exact registered domain participants.

use super::{
    participant::{SessionParticipant, SessionParticipantOperation},
    participants::{
        SessionParticipantBlockedPhase, SessionParticipantError, SessionParticipantKey,
        SessionParticipantRegistry, SessionQuiescenceOutcome,
    },
};

/// One participant operation could not be completed or evidenced.
#[derive(Debug)]
pub(crate) enum SessionCoordinationError {
    Registry(SessionParticipantError),
    MissingOwner(SessionParticipantKey),
    DuplicateOwner {
        key: SessionParticipantKey,
        matches: usize,
    },
    OwnerKeyMismatch {
        registered: SessionParticipantKey,
        reported: SessionParticipantKey,
    },
    OwnerOperation {
        key: SessionParticipantKey,
        operation: SessionParticipantOperation,
        diagnostic: String,
    },
    Incomplete {
        operation: SessionParticipantOperation,
        failures: Vec<String>,
    },
}

impl std::fmt::Display for SessionCoordinationError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Registry(error) => write!(f, "Session participant registry: {error}"),
            Self::DuplicateOwner { key, matches } => write!(
                f,
                "Session participant {} generation {} has {matches} domain owners",
                key.id.get(),
                key.generation
            ),
            Self::MissingOwner(key) => write!(
                f,
                "Session participant {} generation {} has no domain owner",
                key.id.get(),
                key.generation
            ),
            Self::OwnerKeyMismatch {
                registered,
                reported,
            } => write!(
                f,
                "Session participant owner key mismatch: registered {:?}, owner {:?}",
                registered, reported
            ),
            Self::OwnerOperation {
                key,
                operation,
                diagnostic,
            } => write!(
                f,
                "Session participant {} generation {} {operation:?} failed: {diagnostic}",
                key.id.get(),
                key.generation
            ),
            Self::Incomplete {
                operation,
                failures,
            } => write!(
                f,
                "Session participant {operation:?} incomplete: {} failure(s): {}",
                failures.len(),
                failures.join("; ")
            ),
        }
    }
}

impl std::error::Error for SessionCoordinationError {}

/// Coordinates only participants present in both the registry and the
/// composition-owned owner list. It never owns or drops domain resources.
pub(crate) struct SessionParticipantCoordinator;

impl SessionParticipantCoordinator {
    /// Explicitly reopens one blocked participant for a retry of the same
    /// failed phase. The caller must then invoke the matching all-participant
    /// coordinator operation; unrelated phases cannot consume this recovery.
    pub(crate) fn recover_blocked(
        registry: &mut SessionParticipantRegistry,
        key: SessionParticipantKey,
        phase: SessionParticipantBlockedPhase,
    ) -> Result<SessionParticipantKey, SessionCoordinationError> {
        registry
            .recover_blocked(key, phase)
            .map_err(SessionCoordinationError::Registry)
    }

    pub(crate) fn quiesce_all(
        registry: &mut SessionParticipantRegistry,
        participants: &mut [&mut dyn SessionParticipant],
    ) -> Result<(), SessionCoordinationError> {
        let keys = registry
            .begin_quiescence()
            .map_err(SessionCoordinationError::Registry)?;
        let mut failures = Vec::new();

        for key in keys {
            let matches = participants
                .iter()
                .filter(|item| item.key().id == key.id)
                .count();
            if matches > 1 {
                let diagnostic =
                    SessionCoordinationError::DuplicateOwner { key, matches }.to_string();
                let _ = registry.report(
                    key,
                    SessionQuiescenceOutcome::Blocked {
                        diagnostic: diagnostic.clone(),
                    },
                );
                failures.push(diagnostic);
                continue;
            }
            let Some(participant) = participants.iter_mut().find(|item| item.key().id == key.id)
            else {
                let diagnostic = SessionCoordinationError::MissingOwner(key).to_string();
                let _ = registry.report(
                    key,
                    SessionQuiescenceOutcome::Blocked {
                        diagnostic: diagnostic.clone(),
                    },
                );
                failures.push(diagnostic);
                continue;
            };
            let reported_key = participant.key();
            if reported_key != key {
                let diagnostic = SessionCoordinationError::OwnerKeyMismatch {
                    registered: key,
                    reported: reported_key,
                }
                .to_string();
                let _ = registry.report(
                    key,
                    SessionQuiescenceOutcome::Blocked {
                        diagnostic: diagnostic.clone(),
                    },
                );
                failures.push(diagnostic);
                continue;
            }
            match participant.quiesce(key) {
                Ok(outcome) => {
                    if let Err(error) = registry.report(key, outcome) {
                        failures.push(error.to_string());
                    }
                }
                Err(error) => {
                    let diagnostic = error.to_string();
                    let _ = registry.report(
                        key,
                        SessionQuiescenceOutcome::Blocked {
                            diagnostic: diagnostic.clone(),
                        },
                    );
                    failures.push(
                        SessionCoordinationError::OwnerOperation {
                            key,
                            operation: SessionParticipantOperation::Quiesce,
                            diagnostic,
                        }
                        .to_string(),
                    );
                }
            }
        }

        if failures.is_empty() {
            registry
                .validate_all_quiesced()
                .map_err(SessionCoordinationError::Registry)
        } else {
            Err(SessionCoordinationError::Incomplete {
                operation: SessionParticipantOperation::Quiesce,
                failures,
            })
        }
    }

    pub(crate) fn reactivate_all(
        registry: &mut SessionParticipantRegistry,
        participants: &mut [&mut dyn SessionParticipant],
    ) -> Result<(), SessionCoordinationError> {
        let keys = registry
            .begin_reactivation()
            .map_err(SessionCoordinationError::Registry)?;
        let mut failures = Vec::new();

        for key in keys {
            let matches = participants
                .iter()
                .filter(|item| item.key().id == key.id)
                .count();
            if matches > 1 {
                let diagnostic =
                    SessionCoordinationError::DuplicateOwner { key, matches }.to_string();
                let _ = registry.report(
                    key,
                    SessionQuiescenceOutcome::ReactivationBlocked {
                        diagnostic: diagnostic.clone(),
                    },
                );
                failures.push(diagnostic);
                continue;
            }
            let Some(participant) = participants.iter_mut().find(|item| item.key().id == key.id)
            else {
                let diagnostic = SessionCoordinationError::MissingOwner(key).to_string();
                let _ = registry.report(
                    key,
                    SessionQuiescenceOutcome::ReactivationBlocked {
                        diagnostic: diagnostic.clone(),
                    },
                );
                failures.push(diagnostic);
                continue;
            };
            let reported_key = participant.key();
            if reported_key != key {
                let diagnostic = SessionCoordinationError::OwnerKeyMismatch {
                    registered: key,
                    reported: reported_key,
                }
                .to_string();
                let _ = registry.report(
                    key,
                    SessionQuiescenceOutcome::ReactivationBlocked {
                        diagnostic: diagnostic.clone(),
                    },
                );
                failures.push(diagnostic);
                continue;
            }
            match participant.reactivate(key) {
                Ok(outcome) => {
                    if let Err(error) = registry.report(key, outcome) {
                        failures.push(error.to_string());
                    }
                }
                Err(error) => {
                    let diagnostic = error.to_string();
                    let _ = registry.report(
                        key,
                        SessionQuiescenceOutcome::ReactivationBlocked {
                            diagnostic: diagnostic.clone(),
                        },
                    );
                    failures.push(
                        SessionCoordinationError::OwnerOperation {
                            key,
                            operation: SessionParticipantOperation::Reactivate,
                            diagnostic,
                        }
                        .to_string(),
                    );
                }
            }
        }

        if failures.is_empty() {
            Ok(())
        } else {
            Err(SessionCoordinationError::Incomplete {
                operation: SessionParticipantOperation::Reactivate,
                failures,
            })
        }
    }
}
