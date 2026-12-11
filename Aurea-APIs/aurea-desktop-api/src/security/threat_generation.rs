// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — threat intelligence generation lifecycle contracts
// Copyright (C) 2026 Alessandro Ceccarelli

//! Per-source generation lifecycle state and transition invariants.
//!
//! This is an in-memory domain contract, not a persistent manager. A trusted
//! implementation must commit each state transition atomically through
//! Aurea Storage and recover only previously verified snapshots.

use super::{ThreatIntelGeneration, ThreatIntelSourceId};

/// Maximum number of verified generations retained per source by policy.
/// The lifecycle contract retains only the active and one previous generation.
pub const THREAT_INTEL_RETAINED_GENERATIONS_PER_SOURCE: usize = 2;

/// Lifecycle state for one intelligence source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThreatIntelGenerationSet {
    source: ThreatIntelSourceId,
    active: Option<ThreatIntelGeneration>,
    previous: Option<ThreatIntelGeneration>,
    staged: Option<ThreatIntelGeneration>,
}

impl ThreatIntelGenerationSet {
    pub const fn new(source: ThreatIntelSourceId) -> Self {
        Self {
            source,
            active: None,
            previous: None,
            staged: None,
        }
    }

    pub fn source(&self) -> &ThreatIntelSourceId {
        &self.source
    }

    pub fn active(&self) -> Option<&ThreatIntelGeneration> {
        self.active.as_ref()
    }

    pub fn previous(&self) -> Option<&ThreatIntelGeneration> {
        self.previous.as_ref()
    }

    pub fn staged(&self) -> Option<&ThreatIntelGeneration> {
        self.staged.as_ref()
    }

    /// Stage a newer, currently valid generation without changing the active one.
    pub fn stage(
        &mut self,
        candidate: ThreatIntelGeneration,
        now_unix: u64,
    ) -> Result<(), ThreatIntelGenerationError> {
        if candidate.source() != &self.source {
            return Err(ThreatIntelGenerationError::SourceMismatch);
        }
        if !candidate.is_valid_at(now_unix) {
            return Err(ThreatIntelGenerationError::CandidateNotCurrentlyValid);
        }
        if self.staged.is_some() {
            return Err(ThreatIntelGenerationError::StagedGenerationAlreadyExists);
        }
        if let Some(active) = &self.active {
            if candidate.version() <= active.version() {
                return Err(ThreatIntelGenerationError::VersionNotNewer);
            }
        }

        self.staged = Some(candidate);
        Ok(())
    }

    /// Promote the staged generation and retain the prior active generation.
    ///
    /// Persistence implementations must make this state change atomic. This
    /// method alone does not provide crash consistency or authenticate data.
    pub fn activate_staged(
        &mut self,
        now_unix: u64,
    ) -> Result<(), ThreatIntelGenerationError> {
        let staged = self
            .staged
            .as_ref()
            .ok_or(ThreatIntelGenerationError::NoStagedGeneration)?;
        if !staged.is_valid_at(now_unix) {
            return Err(ThreatIntelGenerationError::StagedGenerationNoLongerValid);
        }

        let Some(promoted) = self.staged.take() else {
            return Err(ThreatIntelGenerationError::NoStagedGeneration);
        };
        self.previous = self.active.replace(promoted);
        Ok(())
    }

    /// Discard a staged candidate; active and previous generations are unchanged.
    pub fn discard_staged(&mut self) -> Result<(), ThreatIntelGenerationError> {
        self.staged
            .take()
            .map(|_| ())
            .ok_or(ThreatIntelGenerationError::NoStagedGeneration)
    }

    /// Derive freshness independently for active, previous and staged data.
    pub fn freshness_at(&self, now_unix: u64) -> ThreatIntelGenerationFreshness {
        ThreatIntelGenerationFreshness {
            active: freshness(self.active.as_ref(), now_unix),
            previous: freshness(self.previous.as_ref(), now_unix),
            staged: freshness(self.staged.as_ref(), now_unix),
        }
    }
}

fn freshness(
    generation: Option<&ThreatIntelGeneration>,
    now_unix: u64,
) -> ThreatIntelGenerationState {
    match generation {
        None => ThreatIntelGenerationState::Absent,
        Some(generation) if now_unix < generation.published_at_unix() => {
            ThreatIntelGenerationState::NotYetValid
        }
        Some(generation) if now_unix >= generation.expires_at_unix() => {
            ThreatIntelGenerationState::Expired
        }
        Some(_) => ThreatIntelGenerationState::Current,
    }
}

/// Freshness of one generation slot at a caller-supplied trusted timestamp.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThreatIntelGenerationState {
    Absent,
    NotYetValid,
    Current,
    Expired,
}

/// Freshness projection for all retained slots of one source.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ThreatIntelGenerationFreshness {
    pub active: ThreatIntelGenerationState,
    pub previous: ThreatIntelGenerationState,
    pub staged: ThreatIntelGenerationState,
}

/// Rejected generation lifecycle transition.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThreatIntelGenerationError {
    SourceMismatch,
    CandidateNotCurrentlyValid,
    StagedGenerationAlreadyExists,
    VersionNotNewer,
    NoStagedGeneration,
    StagedGenerationNoLongerValid,
}
