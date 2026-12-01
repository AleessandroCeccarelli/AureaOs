// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Calloop-owned state for an in-flight multi-output display transaction.

use std::{collections::BTreeSet, sync::mpsc::Sender};

use crate::{output::{OutputId, manager::OutputManager}};

/// A prepared logical configuration retained until every KMS participant
/// confirms its first frame at the requested mode.
#[derive(Debug)]
pub(super) struct PendingDisplayConfiguration {
    candidate: OutputManager,
    changed_outputs: Vec<OutputId>,
    awaiting_vblank: BTreeSet<OutputId>,
    invalidated: bool,
    completion: Option<Sender<Result<(), String>>>,
}

impl PendingDisplayConfiguration {
    /// Creates a transaction for outputs whose KMS modes were staged and whose
    /// first post-modeset frames are expected to complete asynchronously.
    ///
    /// The caller must pass the complete set of changed outputs that require
    /// physical presentation. Logical-only changes should be committed outside
    /// this KMS transaction.
    pub(super) fn new(
        candidate: OutputManager,
        changed_outputs: Vec<OutputId>,
        awaiting_outputs: Vec<OutputId>,
    ) -> Result<Self, &'static str> {
        if changed_outputs.is_empty() {
            return Err("display transaction has no changed outputs");
        }
        if awaiting_outputs.is_empty() {
            return Err("display transaction has no KMS participants");
        }

        let mut changed = BTreeSet::new();
        for output_id in &changed_outputs {
            if !changed.insert(*output_id) {
                return Err("display transaction contains a duplicate changed output");
            }
        }

        let mut awaiting_vblank = BTreeSet::new();
        for output_id in &awaiting_outputs {
            if !awaiting_vblank.insert(*output_id) {
                return Err("display transaction contains a duplicate KMS participant");
            }
            if !changed.contains(output_id) {
                return Err("KMS participant is not part of the changed output set");
            }
        }

        Ok(Self {
            candidate,
            changed_outputs,
            awaiting_vblank,
            invalidated: false,
            completion: None,
        })
    }

    pub(super) fn with_completion(mut self, completion: Sender<Result<(), String>>) -> Self {
        self.completion = Some(completion);
        self
    }

    pub(super) fn complete(self, result: Result<(), String>) {
        if let Some(completion) = self.completion {
            let _ = completion.send(result);
        }
    }

    /// Records completion only for an output participating in this transaction.
    pub(super) fn on_vblank(&mut self, output_id: OutputId) -> bool {
        self.awaiting_vblank.remove(&output_id)
    }

    /// Invalidates the candidate only when the removed output participates.
    pub(super) fn invalidate_output(&mut self, output_id: OutputId) {
        if self.changed_outputs.contains(&output_id) {
            self.invalidated = true;
        }
    }

    /// Marks the entire transaction unusable after device loss.
    pub(super) fn invalidate(&mut self) {
        self.invalidated = true;
    }

    pub(super) fn is_ready(&self) -> bool {
        !self.invalidated && self.awaiting_vblank.is_empty()
    }

    pub(super) fn is_invalidated(&self) -> bool {
        self.invalidated
    }

    pub(super) fn awaiting_vblank(&self) -> impl Iterator<Item = OutputId> + '_ {
        self.awaiting_vblank.iter().copied()
    }

    pub(super) fn changed_outputs(&self) -> &[OutputId] {
        &self.changed_outputs
    }

    /// Builds the exact first-frame target from the detached logical candidate.
    pub(super) fn render_target(
        &self,
        output_id: OutputId,
    ) -> Option<crate::renderer::RenderTarget> {
        crate::renderer::RenderTarget::from_output_manager(&self.candidate, output_id)
    }

    /// Consumes the transaction only after the caller has independently
    /// verified KMS batch readiness and successful Wayland publication.
    pub(super) fn into_candidate(self) -> Result<(OutputManager, Vec<OutputId>, Sender<Result<(), String>>), Self> {
        if !self.is_ready() {
            return Err(self);
        }

        let completion = self.completion.unwrap_or_else(|| {
            let (completion, _receiver) = std::sync::mpsc::channel();
            completion
        });
        Ok((self.candidate, self.changed_outputs, completion))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn candidate() -> OutputManager {
        OutputManager::new()
    }

    #[test]
    fn waits_for_every_distinct_output_vblank() {
        let mut transaction =
            PendingDisplayConfiguration::new(candidate(), vec![11, 12], vec![11, 12]).unwrap();

        assert!(!transaction.is_ready());
        assert!(transaction.on_vblank(11));
        assert!(!transaction.is_ready());
        assert!(!transaction.on_vblank(99));
        assert!(transaction.on_vblank(12));
        assert!(transaction.is_ready());
    }

    #[test]
    fn invalidation_prevents_commit_even_after_all_vblanks() {
        let mut transaction =
            PendingDisplayConfiguration::new(candidate(), vec![11], vec![11]).unwrap();

        assert!(transaction.on_vblank(11));
        transaction.invalidate();

        assert!(!transaction.is_ready());
        assert!(transaction.is_invalidated());
        assert!(transaction.into_candidate().is_err());
    }

    #[test]
    fn rejects_empty_or_duplicate_participants() {
        assert!(PendingDisplayConfiguration::new(candidate(), vec![], vec![]).is_err());
        assert!(PendingDisplayConfiguration::new(candidate(), vec![11, 11], vec![11]).is_err());
    }

    #[test]
    fn candidate_can_only_be_taken_after_all_vblanks() {
        let mut transaction =
            PendingDisplayConfiguration::new(candidate(), vec![11], vec![11]).unwrap();

        assert!(transaction.into_candidate().is_err());
        assert!(transaction.on_vblank(11));
        assert!(transaction.into_candidate().is_ok());
    }
}
