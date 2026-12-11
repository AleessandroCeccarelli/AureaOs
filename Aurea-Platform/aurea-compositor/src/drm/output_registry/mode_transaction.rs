// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! mode transaction operations for the Smithay output registry.

use super::*;

impl SmithayOutputRegistry {
    /// Validates and stages a complete set of native output modes.
    /// No presenter is changed until every requested output and native timing
    /// has been checked. If staging any mode fails, all earlier staged modes
    /// are rolled back before the error is returned.
    pub(crate) fn stage_modes(
        &mut self,
        modes: &[(OutputId, u32, u32, u32)],
    ) -> Result<(), String> {
        if self.staged_mode_batch.is_some() {
            return Err("another multi-output KMS mode transaction is still active".into());
        }
        if modes.is_empty() {
            return Err("cannot stage an empty KMS mode batch".into());
        }
        let mut seen = HashSet::with_capacity(modes.len());
        for (output_id, width, height, refresh_millihz) in modes {
            if !seen.insert(*output_id) {
                return Err(format!(
                    "output {output_id} appears more than once in the KMS mode batch"
                ));
            }
            let presenter = self.outputs.get(output_id).ok_or_else(|| {
                format!("no Smithay presenter is registered for output {output_id}")
            })?;
            presenter
                .validate_mode(*width, *height, *refresh_millihz)
                .map_err(|error| format!("output {output_id}: {error}"))?;
        }

        let mut staged = Vec::with_capacity(modes.len());
        for (output_id, width, height, refresh_millihz) in modes {
            let result = self
                .outputs
                .get_mut(output_id)
                .expect("presenter existence was validated before staging")
                .ensure_mode(*width, *height, *refresh_millihz);
            match result {
                Ok(true) => staged.push(*output_id),
                Ok(false) => {}
                Err(error) => {
                    let mut rollback_errors = Vec::new();
                    let mut rollback_pending = HashSet::new();
                    for staged_id in staged.iter().rev().copied() {
                        if let Some(presenter) = self.outputs.get_mut(&staged_id) {
                            if let Err(rollback) = presenter.abort_staged_mode() {
                                rollback_pending.insert(staged_id);
                                rollback_errors.push(format!("output {staged_id}: {rollback}"));
                            }
                        }
                    }
                    if rollback_errors.is_empty() {
                        return Err(format!("output {output_id}: {error}"));
                    }

                    // Retain every failed rollback target so recovery can retry it.
                    self.staged_mode_batch = Some(rollback_pending);
                    self.awaiting_mode_vblank = None;
                    // A failed partial rollback must enter the same safe-point
                    // recovery path used for unplugged/invalidated transactions.
                    // Otherwise retry_invalidated_mode_batch() would never retry
                    // these retained rollback targets.
                    self.invalidated_mode_batch = true;
                    return Err(format!(
                        "output {output_id}: {error}; KMS batch rollback failed: {}",
                        rollback_errors.join("; ")
                    ));
                }
            }
        }

        if !staged.is_empty() {
            let participants = staged.into_iter().collect::<HashSet<_>>();
            self.awaiting_mode_vblank = Some(participants.clone());
            self.staged_mode_batch = Some(participants);
        }
        Ok(())
    }

    /// Returns the exact outputs that changed native mode in the active batch.
    pub(crate) fn staged_mode_outputs(&self) -> Vec<OutputId> {
        self.staged_mode_batch
            .as_ref()
            .map(|outputs| outputs.iter().copied().collect())
            .unwrap_or_default()
    }

    /// Returns true only after every participant has completed its first
    /// post-modeset frame and the batch is still eligible for finalization.
    ///
    /// An empty wait set is deliberately not a commit: the transaction owner
    /// must first publish the matching logical/Wayland configuration.
    pub(crate) fn staged_mode_batch_ready(&self) -> bool {
        self.staged_mode_batch.is_some()
            && self
                .awaiting_mode_vblank
                .as_ref()
                .is_some_and(HashSet::is_empty)
            && !self.invalidated_mode_batch
    }

    /// Finalizes the complete staged batch after its owner has published the
    /// matching logical/Wayland state. Until this call, every presenter retains
    /// its rollback target even after all matching VBlanks have arrived.
    pub(crate) fn finalize_staged_mode_batch(&mut self) -> Result<(), String> {
        if self.invalidated_mode_batch {
            return Err("cannot finalize an invalidated KMS mode batch".into());
        }
        if !self.staged_mode_batch_ready() {
            return Err("KMS mode batch has not completed every participant VBlank".into());
        }

        let output_ids = self
            .staged_mode_batch
            .as_ref()
            .expect("readiness requires an active staged batch")
            .iter()
            .copied()
            .collect::<Vec<_>>();

        for output_id in &output_ids {
            let presenter = self.outputs.get(output_id).ok_or_else(|| {
                format!("no Smithay presenter is registered for output {output_id}")
            })?;
            if presenter.has_pending_frame() {
                return Err(format!("output {output_id} still has a pending KMS frame"));
            }
            if !presenter.can_commit_staged_mode() {
                return Err(format!(
                    "output {output_id} has no VBlank-completed staged mode"
                ));
            }
        }

        for output_id in &output_ids {
            let committed = self
                .outputs
                .get_mut(output_id)
                .expect("presenter existence was validated before finalization")
                .commit_staged_mode();
            debug_assert!(committed, "mode commit preflight changed unexpectedly");
        }

        self.staged_mode_batch = None;
        self.awaiting_mode_vblank = None;
        self.invalidated_mode_batch = false;
        Ok(())
    }

    /// Rolls back every staged mode in a batch that has not been submitted.
    ///
    /// All presenters are visited even when one rollback fails, so the caller
    /// receives a complete list of outputs that could not be restored.
    pub(crate) fn abort_staged_modes(&mut self, output_ids: &[OutputId]) -> Result<(), String> {
        let mut errors = Vec::new();
        let mut seen = std::collections::HashSet::with_capacity(output_ids.len());
        for output_id in output_ids.iter().rev() {
            if !seen.insert(*output_id) {
                continue;
            }
            let Some(presenter) = self.outputs.get_mut(output_id) else {
                errors.push(format!(
                    "cannot roll back output {output_id}: Smithay presenter is no longer registered"
                ));
                continue;
            };
            if let Err(error) = presenter.abort_staged_mode() {
                errors.push(format!("output {output_id}: {error}"));
            }
        }

        let covers_complete_batch = self
            .staged_mode_batch
            .as_ref()
            .is_none_or(|batch| batch.iter().all(|output_id| seen.contains(output_id)));

        // Keep transaction metadata until every physical rollback succeeds.
        if errors.is_empty() && covers_complete_batch {
            self.staged_mode_batch = None;
            self.awaiting_mode_vblank = None;
            self.invalidated_mode_batch = false;
            Ok(())
        } else if errors.is_empty() {
            // A partial abort leaves the batch physically mixed: some CRTCs
            // have reverted while others still use the staged timing. Treat it
            // as invalidated and retry the complete retained batch at a safe
            // point instead of allowing rendering or a later commit to proceed.
            self.invalidated_mode_batch = true;
            Err("rollback request did not cover the complete staged KMS batch".into())
        } else {
            // A failed rollback is not a completed abort. Keep the remaining
            // rollback targets and schedule safe-point retries after any queued
            // frame completes; otherwise publication/render failure paths can
            // strand a staged batch that is no longer owned by a live request.
            self.invalidated_mode_batch = true;
            Err(errors.join("; "))
        }
    }

    /// Retries rollback after an invalidated batch becomes safe to recover.
    ///
    /// A queued KMS frame must first complete its matching VBlank. Returning
    /// false tells the caller to defer rendering/configuration work until that
    /// event arrives; a rollback error leaves all remaining targets available
    /// for the next event-loop safe point.
    pub(crate) fn retry_invalidated_mode_batch(&mut self) -> Result<bool, String> {
        if !self.invalidated_mode_batch {
            return Ok(true);
        }
        let has_pending_frame =
            self.staged_mode_batch
                .as_ref()
                .into_iter()
                .flatten()
                .any(|output_id| {
                    self.outputs
                        .get(output_id)
                        .is_some_and(SmithayDrmOutput::has_pending_frame)
                });
        if has_pending_frame {
            return Ok(false);
        }
        self.abort_staged_mode_batch()?;
        Ok(true)
    }

    /// Aborts the complete active KMS transaction, never just one output.
    pub(crate) fn abort_staged_mode_batch(&mut self) -> Result<(), String> {
        let Some(output_ids) = self
            .staged_mode_batch
            .as_ref()
            .map(|ids| ids.iter().copied().collect::<Vec<_>>())
        else {
            return Ok(());
        };
        self.abort_staged_modes(&output_ids)
    }
}
