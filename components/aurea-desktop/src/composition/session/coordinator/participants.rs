// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop composition
// Copyright (C) 2026 Alessandro Ceccarelli

//! Generation-scoped inventory and quiescence state for Session participants.

/// Stable identity assigned by the composition root to one participant slot.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct SessionParticipantId(u64);

impl SessionParticipantId {
    pub(crate) const fn get(self) -> u64 {
        self.0
    }
}

/// Domain owning the participant's resources and quiescence operation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SessionParticipantKind {
    Display,
    Input,
}

/// Lifecycle observed by the Session coordinator.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SessionParticipantState {
    Active,
    Quiescing,
    Quiesced,
    Reactivating,
    Blocked,
}

/// Operation that placed a participant in Blocked state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SessionParticipantBlockedPhase {
    Quiesce,
    Reactivate,
}

/// Generation-scoped identity. A stale result cannot satisfy a later cycle.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct SessionParticipantKey {
    pub(crate) id: SessionParticipantId,
    pub(crate) generation: u64,
}

/// Result reported by the participant that owns the actual resources.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum SessionQuiescenceOutcome {
    Quiesced,
    Reactivated,
    Blocked { diagnostic: String },
    ReactivationBlocked { diagnostic: String },
}

/// One participant inventory record. It contains no device handle or descriptor.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct SessionParticipantRecord {
    key: SessionParticipantKey,
    kind: SessionParticipantKind,
    state: SessionParticipantState,
    blocked_phase: Option<SessionParticipantBlockedPhase>,
}

impl SessionParticipantRecord {
    pub(crate) const fn key(&self) -> SessionParticipantKey {
        self.key
    }

    pub(crate) const fn kind(&self) -> SessionParticipantKind {
        self.kind
    }

    pub(crate) const fn state(&self) -> SessionParticipantState {
        self.state
    }
}

/// Errors are explicit so stale, duplicate and incomplete reports cannot be
/// interpreted as successful quiescence.
#[derive(Debug)]
pub(crate) enum SessionParticipantError {
    IdExhausted,
    GenerationExhausted,
    UnknownParticipant(SessionParticipantKey),
    StaleGeneration {
        id: SessionParticipantId,
        expected: u64,
        actual: u64,
    },
    InvalidState {
        key: SessionParticipantKey,
        state: SessionParticipantState,
    },
    ParticipantBlocked {
        key: SessionParticipantKey,
        diagnostic: String,
    },
    ParticipantsNotQuiesced(Vec<SessionParticipantKey>),
}

impl std::fmt::Display for SessionParticipantError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::IdExhausted => write!(f, "Session participant identity space exhausted"),
            Self::GenerationExhausted => write!(f, "Session participant generation exhausted"),
            Self::UnknownParticipant(key) => write!(
                f,
                "unknown Session participant {} generation {}",
                key.id.get(),
                key.generation
            ),
            Self::StaleGeneration {
                id,
                expected,
                actual,
            } => write!(
                f,
                "stale Session participant {} generation {actual}; expected {expected}",
                id.get()
            ),
            Self::InvalidState { key, state } => write!(
                f,
                "Session participant {} generation {} cannot accept this operation in state {state:?}",
                key.id.get(),
                key.generation
            ),
            Self::ParticipantBlocked { key, diagnostic } => write!(
                f,
                "Session participant {} generation {} is blocked: {diagnostic}",
                key.id.get(),
                key.generation
            ),
            Self::ParticipantsNotQuiesced(keys) => write!(
                f,
                "{} Session participants have not reached Quiesced",
                keys.len()
            ),
        }
    }
}

impl std::error::Error for SessionParticipantError {}

/// Owns the inventory and state transitions, not participant resources.
/// All methods are intended for the compositor owner thread.
pub(crate) struct SessionParticipantRegistry {
    records: Vec<SessionParticipantRecord>,
    next_id: u64,
}

impl SessionParticipantRegistry {
    pub(crate) fn new() -> Self {
        Self {
            records: Vec::new(),
            next_id: 1,
        }
    }

    /// Registers a participant before it acquires or retains Session resources.
    pub(crate) fn register(
        &mut self,
        kind: SessionParticipantKind,
    ) -> Result<SessionParticipantKey, SessionParticipantError> {
        let id = SessionParticipantId(self.next_id);
        self.next_id = self
            .next_id
            .checked_add(1)
            .ok_or(SessionParticipantError::IdExhausted)?;
        let key = SessionParticipantKey { id, generation: 1 };
        self.records.push(SessionParticipantRecord {
            key,
            kind,
            state: SessionParticipantState::Active,
            blocked_phase: None,
        });
        Ok(key)
    }

    /// Starts or resumes quiescence for every Active or Quiescing participant.
    pub(crate) fn begin_quiescence(
        &mut self,
    ) -> Result<Vec<SessionParticipantKey>, SessionParticipantError> {
        let mut keys = Vec::new();
        for record in &mut self.records {
            match record.state {
                SessionParticipantState::Active => {
                    record.state = SessionParticipantState::Quiescing;
                    record.blocked_phase = None;
                    keys.push(record.key);
                }
                // Retry a previously incomplete operation with the same exact
                // generation. Participant quiesce implementations must be idempotent.
                SessionParticipantState::Quiescing => keys.push(record.key),
                SessionParticipantState::Quiesced
                | SessionParticipantState::Reactivating
                | SessionParticipantState::Blocked => {}
            }
        }
        Ok(keys)
    }

    /// Applies an exact generation-matched outcome from the resource owner. Repeated
    /// Quiesced reports are accepted only in the matching Quiescing state.
    pub(crate) fn report(
        &mut self,
        key: SessionParticipantKey,
        outcome: SessionQuiescenceOutcome,
    ) -> Result<(), SessionParticipantError> {
        let Some(record) = self
            .records
            .iter_mut()
            .find(|record| record.key.id == key.id)
        else {
            return Err(SessionParticipantError::UnknownParticipant(key));
        };
        if record.key.generation != key.generation {
            return Err(SessionParticipantError::StaleGeneration {
                id: key.id,
                expected: record.key.generation,
                actual: key.generation,
            });
        }
        let expected_state = match &outcome {
            SessionQuiescenceOutcome::Reactivated
            | SessionQuiescenceOutcome::ReactivationBlocked { .. } => {
                SessionParticipantState::Reactivating
            }
            SessionQuiescenceOutcome::Quiesced | SessionQuiescenceOutcome::Blocked { .. } => {
                SessionParticipantState::Quiescing
            }
        };
        if record.state != expected_state {
            return Err(SessionParticipantError::InvalidState {
                key,
                state: record.state,
            });
        }
        match outcome {
            SessionQuiescenceOutcome::Quiesced => {
                record.state = SessionParticipantState::Quiesced;
                record.blocked_phase = None;
                Ok(())
            }
            SessionQuiescenceOutcome::Reactivated => {
                record.state = SessionParticipantState::Active;
                record.blocked_phase = None;
                Ok(())
            }
            SessionQuiescenceOutcome::Blocked { diagnostic } => {
                record.state = SessionParticipantState::Blocked;
                record.blocked_phase = Some(SessionParticipantBlockedPhase::Quiesce);
                Err(SessionParticipantError::ParticipantBlocked { key, diagnostic })
            }
            SessionQuiescenceOutcome::ReactivationBlocked { diagnostic } => {
                record.state = SessionParticipantState::Blocked;
                record.blocked_phase = Some(SessionParticipantBlockedPhase::Reactivate);
                Err(SessionParticipantError::ParticipantBlocked { key, diagnostic })
            }
        }
    }

    /// Returns success only when every registered participant is Quiesced.
    pub(crate) fn validate_all_quiesced(&self) -> Result<(), SessionParticipantError> {
        let pending = self
            .records
            .iter()
            .filter(|record| record.state != SessionParticipantState::Quiesced)
            .map(|record| record.key)
            .collect::<Vec<_>>();
        if pending.is_empty() {
            Ok(())
        } else {
            Err(SessionParticipantError::ParticipantsNotQuiesced(pending))
        }
    }

    /// Starts or resumes activation for participants that are Quiesced or
    /// already Reactivating. Active participants are left untouched after a
    /// partial success; retrying must not reactivate them a second time.
    /// Actual descriptor reacquisition remains the participant's responsibility.
    pub(crate) fn begin_reactivation(
        &mut self,
    ) -> Result<Vec<SessionParticipantKey>, SessionParticipantError> {
        if let Some(record) = self.records.iter().find(|record| {
            !matches!(
                record.state,
                SessionParticipantState::Quiesced
                    | SessionParticipantState::Reactivating
                    | SessionParticipantState::Active
            )
        }) {
            return Err(SessionParticipantError::InvalidState {
                key: record.key,
                state: record.state,
            });
        }

        // Preflight every generation for Quiesced records before mutating any
        // record. Reactivating records keep their in-flight generation.
        let mut next_generations = Vec::with_capacity(self.records.len());
        for record in &self.records {
            next_generations.push(match record.state {
                SessionParticipantState::Quiesced => Some(
                    record
                        .key
                        .generation
                        .checked_add(1)
                        .ok_or(SessionParticipantError::GenerationExhausted)?,
                ),
                SessionParticipantState::Reactivating => Some(record.key.generation),
                SessionParticipantState::Active => None,
                state => {
                    return Err(SessionParticipantError::InvalidState {
                        key: record.key,
                        state,
                    });
                }
            });
        }

        let mut keys = Vec::with_capacity(self.records.len());
        for (record, generation) in self.records.iter_mut().zip(next_generations) {
            if let Some(generation) = generation {
                record.key.generation = generation;
                record.state = SessionParticipantState::Reactivating;
                keys.push(record.key);
            }
        }
        Ok(keys)
    }

    /// Explicitly reopens a blocked operation for a controlled retry.
    /// The caller must choose the same operation phase that originally failed;
    /// generation is preserved so the domain owner can resume idempotently.
    pub(crate) fn recover_blocked(
        &mut self,
        key: SessionParticipantKey,
        phase: SessionParticipantBlockedPhase,
    ) -> Result<SessionParticipantKey, SessionParticipantError> {
        let Some(record) = self
            .records
            .iter_mut()
            .find(|record| record.key.id == key.id)
        else {
            return Err(SessionParticipantError::UnknownParticipant(key));
        };
        if record.key.generation != key.generation {
            return Err(SessionParticipantError::StaleGeneration {
                id: key.id,
                expected: record.key.generation,
                actual: key.generation,
            });
        }
        if record.state != SessionParticipantState::Blocked || record.blocked_phase != Some(phase) {
            return Err(SessionParticipantError::InvalidState {
                key,
                state: record.state,
            });
        }
        record.state = match phase {
            SessionParticipantBlockedPhase::Quiesce => SessionParticipantState::Quiescing,
            SessionParticipantBlockedPhase::Reactivate => SessionParticipantState::Reactivating,
        };
        record.blocked_phase = None;
        Ok(record.key)
    }

    /// Cancels a registration that never acquired Session-backed resources.
    /// This is the rollback path when admission fails after inventory insertion.
    pub(crate) fn cancel_unadmitted(
        &mut self,
        key: SessionParticipantKey,
    ) -> Result<(), SessionParticipantError> {
        let Some(index) = self
            .records
            .iter()
            .position(|record| record.key.id == key.id)
        else {
            return Err(SessionParticipantError::UnknownParticipant(key));
        };
        let record = &self.records[index];
        if record.key.generation != key.generation {
            return Err(SessionParticipantError::StaleGeneration {
                id: key.id,
                expected: record.key.generation,
                actual: key.generation,
            });
        }
        if record.state != SessionParticipantState::Active {
            return Err(SessionParticipantError::InvalidState {
                key,
                state: record.state,
            });
        }
        self.records.remove(index);
        Ok(())
    }

    /// Removes a participant only after its owner has reported Quiesced and
    /// its Session-backed resources have been retired by that owner.
    pub(crate) fn retire_quiesced(
        &mut self,
        key: SessionParticipantKey,
    ) -> Result<(), SessionParticipantError> {
        let Some(index) = self
            .records
            .iter()
            .position(|record| record.key.id == key.id)
        else {
            return Err(SessionParticipantError::UnknownParticipant(key));
        };
        let record = &self.records[index];
        if record.key.generation != key.generation {
            return Err(SessionParticipantError::StaleGeneration {
                id: key.id,
                expected: record.key.generation,
                actual: key.generation,
            });
        }
        if record.state != SessionParticipantState::Quiesced {
            return Err(SessionParticipantError::InvalidState {
                key,
                state: record.state,
            });
        }
        self.records.remove(index);
        Ok(())
    }

    pub(crate) fn snapshot(&self) -> &[SessionParticipantRecord] {
        &self.records
    }
}
