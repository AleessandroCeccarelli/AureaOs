// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Owns the active Smithay GLES presenter for each logical DRM output.

use std::collections::{HashMap, HashSet};
use std::fmt;

use smithay::{backend::drm::DrmNode, reexports::drm::control::crtc};

use crate::{drm::smithay_output::SmithayDrmOutput, output::OutputId};

fn output_device_id(output_id: OutputId) -> u64 {
    (output_id >> 32) as u64
}

/// Errors returned when the Smithay output ownership registry is inconsistent.
#[derive(Debug)]
pub(crate) enum SmithayOutputRegistryError {
    DuplicateOutput(OutputId),
    DuplicateCrtc(crtc::Handle),
    OutputDeviceMismatch {
        output_id: OutputId,
        presenter_device_id: u64,
    },
}

impl fmt::Display for SmithayOutputRegistryError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DuplicateOutput(output_id) => {
                write!(
                    formatter,
                    "Smithay presenter already registered for output {output_id}"
                )
            }
            Self::DuplicateCrtc(crtc) => {
                write!(formatter, "Smithay presenter already owns CRTC {crtc:?}")
            }
            Self::OutputDeviceMismatch {
                output_id,
                presenter_device_id,
            } => write!(
                formatter,
                "output {output_id} encodes DRM device {}, but its Smithay presenter belongs to device {presenter_device_id}",
                output_device_id(*output_id)
            ),
        }
    }
}

impl std::error::Error for SmithayOutputRegistryError {}

/// Exclusive ownership of Smithay presenters, indexed by AureaOS output ID.
#[derive(Default)]
pub(crate) struct SmithayOutputRegistry {
    outputs: HashMap<OutputId, SmithayDrmOutput>,
    /// Outputs whose first post-modeset frame must all complete before commit.
    staged_mode_batch: Option<HashSet<OutputId>>,
    /// Members still waiting for their first post-modeset VBlank.
    awaiting_mode_vblank: Option<HashSet<OutputId>>,
    /// True when a participant disappeared and surviving staged modes must roll back.
    invalidated_mode_batch: bool,
}

impl SmithayOutputRegistry {
    pub(crate) fn new() -> Self {
        Self::default()
    }

    pub(crate) fn get(&self, output_id: OutputId) -> Option<&SmithayDrmOutput> {
        self.outputs.get(&output_id)
    }

    pub(crate) fn get_mut(&mut self, output_id: OutputId) -> Option<&mut SmithayDrmOutput> {
        self.outputs.get_mut(&output_id)
    }

    pub(crate) fn iter(&self) -> impl Iterator<Item = (&OutputId, &SmithayDrmOutput)> {
        self.outputs.iter()
    }

    /// Whether any active presenter has asynchronous cursor work to display.
    pub(crate) fn has_pending_cursor_work(&self) -> bool {
        self.outputs
            .values()
            .any(SmithayDrmOutput::has_pending_cursor_work)
    }

    pub(crate) fn insert(
        &mut self,
        output_id: OutputId,
        presenter: SmithayDrmOutput,
    ) -> Result<(), SmithayOutputRegistryError> {
        if self.outputs.contains_key(&output_id) {
            return Err(SmithayOutputRegistryError::DuplicateOutput(output_id));
        }

        let crtc = presenter.crtc();
        let device_id = output_device_id(output_id);
        let presenter_device_id = presenter.node().dev_id() as u64;
        if presenter_device_id != device_id {
            return Err(SmithayOutputRegistryError::OutputDeviceMismatch {
                output_id,
                presenter_device_id,
            });
        }
        let presenter_node = presenter.node();
        if self
            .outputs
            .values()
            .any(|existing| existing.node() == presenter_node && existing.crtc() == crtc)
        {
            return Err(SmithayOutputRegistryError::DuplicateCrtc(crtc));
        }

        self.outputs.insert(output_id, presenter);
        Ok(())
    }

    /// Validates and stages a complete set of native output modes.
    ///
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
        }

        for output_id in &output_ids {
            self.outputs
                .get_mut(output_id)
                .expect("presenter existence was validated before finalization")
                .commit_staged_mode();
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

    /// Returns whether a Smithay presenter on this DRM device owns the CRTC.
    ///
    /// CRTC handles are device-local and can have the same numeric value on
    /// different GPUs. Device identity must therefore participate in every
    /// lookup, including idle-output ownership checks.
    pub(crate) fn owns_crtc(
        &self,
        node: smithay::backend::drm::DrmNode,
        crtc: crtc::Handle,
    ) -> bool {
        self.outputs
            .values()
            .any(|output| output.node() == node && output.crtc() == crtc)
    }

    /// Returns the output identifier for a presenter owning this device/CRTC.
    pub(crate) fn output_for_crtc(
        &self,
        node: smithay::backend::drm::DrmNode,
        crtc: crtc::Handle,
    ) -> Option<OutputId> {
        self.outputs.iter().find_map(|(output_id, output)| {
            (output.node() == node && output.crtc() == crtc).then_some(*output_id)
        })
    }

    /// Completes a queued frame only for the presenter owning this device/CRTC.
    ///
    /// Returns the output whose queued frame completed, or None when this
    /// VBlank did not advance a Smithay presenter. CRTC handles are device-local.
    pub(crate) fn on_vblank(
        &mut self,
        node: smithay::backend::drm::DrmNode,
        crtc: crtc::Handle,
    ) -> Result<Option<OutputId>, String> {
        let Some(output_id) = self.output_for_crtc(node.clone(), crtc) else {
            return Ok(None);
        };
        let completed = self
            .outputs
            .get_mut(&output_id)
            .expect("output identity was resolved from the registry")
            .frame_submitted()?;
        if !completed {
            return Ok(None);
        }

        if let Some(awaiting) = self.awaiting_mode_vblank.as_mut() {
            awaiting.remove(&output_id);
            // Do not commit here. The transaction owner must publish the
            // corresponding logical and Wayland configuration first, then call
            // finalize_staged_mode_batch(). Keeping the staged batch alive also
            // preserves rollback targets if publication fails.
        }

        // A VBlank completes presentation only. It never finalizes a mode
        // transaction: that requires an explicit commit after publication.
        Ok(Some(output_id))
    }

    /// Invalidates a transaction when one of its DRM devices is unplugged.
    ///
    /// The removed device can no longer be rolled back through KMS. Surviving
    /// participants are retained and rolled back; if they still have queued
    /// frames, recovery is deferred until their matching VBlanks arrive.
    pub(crate) fn invalidate_batch_for_device(&mut self, device_id: u64) -> Result<(), String> {
        let Some(batch) = self.staged_mode_batch.as_mut() else {
            return Ok(());
        };
        let removed = batch
            .iter()
            .copied()
            .filter(|output_id| output_device_id(*output_id) == device_id)
            .collect::<Vec<_>>();
        if removed.is_empty() {
            return Ok(());
        }
        self.invalidated_mode_batch = true;
        for output_id in removed {
            batch.remove(&output_id);
            if let Some(awaiting) = self.awaiting_mode_vblank.as_mut() {
                awaiting.remove(&output_id);
            }
        }
        if self
            .awaiting_mode_vblank
            .as_ref()
            .is_none_or(HashSet::is_empty)
        {
            self.abort_staged_mode_batch()?;
        }
        Ok(())
    }

    /// Invalidates an in-flight mode transaction when one output disappears.
    ///
    /// The vanished output can no longer participate in a commit. Its rollback
    /// target is discarded with the presenter, while every surviving participant
    /// remains staged until its queued frame is safe and the batch is rolled back.
    pub(crate) fn invalidate_batch_for_output(
        &mut self,
        output_id: OutputId,
    ) -> Result<(), String> {
        let Some(batch) = self.staged_mode_batch.as_mut() else {
            return Ok(());
        };
        if !batch.remove(&output_id) {
            return Ok(());
        }

        self.invalidated_mode_batch = true;
        if let Some(awaiting) = self.awaiting_mode_vblank.as_mut() {
            awaiting.remove(&output_id);
        }
        if self
            .awaiting_mode_vblank
            .as_ref()
            .is_none_or(HashSet::is_empty)
        {
            self.abort_staged_mode_batch()?;
        }
        Ok(())
    }

    pub(crate) fn remove(&mut self, output_id: OutputId) -> Option<SmithayDrmOutput> {
        // Lifecycle callers invalidate the output's transaction membership
        // before removing its presenter; keeping this method side-effect free
        // makes ownership teardown explicit and its failure reportable.
        self.outputs.remove(&output_id)
    }

    /// Drops presenters belonging to a DRM device.
    ///
    /// AureaOS OutputId reserves its upper 32 bits for the DRM device ID.
    pub(crate) fn remove_device(&mut self, device_id: u64) {
        // A disappearing DRM device invalidates, rather than completes, every
        // transaction that included one of its CRTCs. Keep the participant IDs
        // so neither VBlank nor a later caller can commit the surviving subset.
        self.outputs
            .retain(|output_id, _| output_device_id(*output_id) != device_id);
    }

    /// Disables one presenter before recovering a failed frame completion.
    ///
    /// A failed VBlank completion leaves the submitted buffer ownership
    /// uncertain. A successful KMS clear is the only safe point at which the
    /// registry may release its pending-frame guard and attempt mode rollback.
    pub(crate) fn disable_output(&mut self, output_id: OutputId) -> Result<(), String> {
        let presenter = self.outputs.get_mut(&output_id).ok_or_else(|| {
            format!("cannot disable missing Smithay presenter for output {output_id}")
        })?;
        presenter
            .disable()
            .map_err(|error| format!("output {output_id}: {error}"))
    }

    /// Disables every presenter belonging to one DRM device.
    ///
    /// Presenters remain registered if any disable operation fails. Callers
    /// must not release their GBM/GLES/DRM dependencies until this succeeds.
    pub(crate) fn disable_device(&mut self, device_id: u64) -> Result<(), String> {
        let mut errors = Vec::new();
        for (output_id, presenter) in self.outputs.iter_mut() {
            if output_device_id(*output_id) != device_id {
                continue;
            }
            if let Err(error) = presenter.disable() {
                errors.push(format!("output {output_id}: {error}"));
            }
        }
        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors.join("; "))
        }
    }

    /// Disables every active KMS output before releasing any presenter resources.
    ///
    /// All presenters remain owned by the registry if any disable operation
    /// fails, so their GBM buffers cannot be dropped while scanout may use them.
    pub(crate) fn disable_all(&mut self) -> Result<(), String> {
        let mut errors = Vec::new();
        for (output_id, presenter) in self.outputs.iter_mut() {
            if let Err(error) = presenter.disable() {
                errors.push(format!("output {output_id}: {error}"));
            }
        }
        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors.join("; "))
        }
    }

    pub(crate) fn clear(&mut self) {
        self.staged_mode_batch = None;
        self.awaiting_mode_vblank = None;
        self.invalidated_mode_batch = false;
        self.outputs.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::output_device_id;

    #[test]
    fn output_identity_keeps_device_id_in_the_upper_32_bits() {
        let first = (17_u128 << 32) | 3;
        let second = (18_u128 << 32) | 3;

        assert_eq!(output_device_id(first), 17);
        assert_eq!(output_device_id(second), 18);
        assert_ne!(output_device_id(first), output_device_id(second));
    }
}
