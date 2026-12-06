// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Owns the active Smithay GLES presenter for each logical DRM output.

use std::{
    collections::{HashMap, HashSet},
    fmt,
    time::Duration,
};

use smithay::reexports::drm::control::crtc;

use crate::{drm::smithay_output::SmithayDrmOutput, output::OutputId};

/// Errors returned when the Smithay output ownership registry is inconsistent.
#[derive(Debug)]
pub(crate) enum SmithayOutputRegistryError {
    DuplicateOutput(OutputId),
    DuplicateCrtc(crtc::Handle),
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
        }
    }
}

impl std::error::Error for SmithayOutputRegistryError {}

/// Exclusive ownership of Smithay presenters, indexed by AureaOS output ID.
#[derive(Default)]
pub(crate) struct SmithayOutputRegistry {
    outputs: HashMap<OutputId, SmithayDrmOutput>,
    /// Page-flip events invalidated by a successful KMS disable. These remain
    /// device-scoped because a session pause may recreate presenters before
    /// the already queued DRM event is dispatched.
    retired_page_flip_events: RetiredPageFlipEvents,
    /// Outputs whose first post-modeset frame must all complete before commit.
    staged_mode_batch: Option<HashSet<OutputId>>,
    /// Members still waiting for their first post-modeset VBlank.
    awaiting_mode_vblank: Option<HashSet<OutputId>>,
    /// Outputs whose first KMS frame has completed during this compositor lifetime.
    first_presented_outputs: HashSet<OutputId>,
    /// True when a participant disappeared and surviving staged modes must roll back.
    invalidated_mode_batch: bool,
}

#[derive(Default)]
struct RetiredPageFlipEvents {
    pending: HashMap<(u64, u32), usize>,
}

impl RetiredPageFlipEvents {
    fn record(&mut self, device_id: u64, crtc_id: u32) {
        let count = self.pending.entry((device_id, crtc_id)).or_default();
        *count = count.saturating_add(1);
    }

    fn consume(&mut self, device_id: u64, crtc_id: u32) -> bool {
        let key = (device_id, crtc_id);
        let Some(count) = self.pending.get_mut(&key) else {
            return false;
        };
        if *count > 1 {
            *count -= 1;
        } else {
            self.pending.remove(&key);
        }
        true
    }

    fn forget_device(&mut self, device_id: u64) {
        self.pending
            .retain(|(pending_device_id, _), _| *pending_device_id != device_id);
    }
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

    /// Lists presenters whose queued KMS frame exceeded the supplied deadline.
    /// Detection does not alter buffer ownership; callers must disable the output.
    pub(crate) fn expired_pending_frames(&self, timeout: Duration) -> Vec<OutputId> {
        self.outputs
            .iter()
            .filter_map(|(output_id, presenter)| {
                presenter
                    .pending_frame_exceeded(timeout)
                    .then_some(*output_id)
            })
            .collect()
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
        let device_id = (output_id >> 32) as u64;
        if self.outputs.iter().any(|(existing_id, existing)| {
            ((*existing_id >> 32) as u64) == device_id && existing.crtc() == crtc
        }) {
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
        let device_id = node.dev_id() as u64;
        self.outputs.iter().any(|(output_id, output)| {
            ((*output_id >> 32) as u64) == device_id && output.crtc() == crtc
        })
    }

    /// Returns the output identifier for a presenter owning this device/CRTC.
    pub(crate) fn output_for_crtc(
        &self,
        node: smithay::backend::drm::DrmNode,
        crtc: crtc::Handle,
    ) -> Option<OutputId> {
        let device_id = node.dev_id() as u64;
        self.outputs.iter().find_map(|(output_id, output)| {
            (((*output_id >> 32) as u64) == device_id && output.crtc() == crtc)
                .then_some(*output_id)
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
        let device_id = node.dev_id() as u64;
        // A successful clear can invalidate Smithay's pending-frame state
        // while its already queued DRM event is still waiting in Calloop.
        // Consume that event before looking up a newly created presenter on
        // the same device/CRTC, or it could complete the wrong frame.
        if self
            .retired_page_flip_events
            .consume(device_id, u32::from(crtc))
        {
            return Ok(None);
        }
        let Some(output_id) = self.outputs.iter().find_map(|(output_id, output)| {
            (((*output_id >> 32) as u64) == device_id && output.crtc() == crtc)
                .then_some(*output_id)
        }) else {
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

        if self.first_presented_outputs.insert(output_id) {
            eprintln!(
                "AureaOS graphics: first KMS frame completed; output={} drm_node={} crtc={:?}",
                output_id, node, crtc
            );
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
            .filter(|output_id| ((*output_id >> 32) as u64) == device_id)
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
            .retain(|output_id, _| (*output_id >> 32) as u64 != device_id);
    }

    /// Drops stale-event guards only after the DRM device and its notifier
    /// have been removed, so no event from their file descriptor can recur.
    pub(crate) fn forget_retired_page_flips_for_device(&mut self, device_id: u64) {
        self.retired_page_flip_events.forget_device(device_id);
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
        let had_pending_frame = presenter.has_pending_frame();
        let device_id = (output_id >> 32) as u64;
        let crtc_id = u32::from(presenter.crtc());
        presenter
            .disable()
            .map_err(|error| format!("output {output_id}: {error}"))?;
        if had_pending_frame {
            self.retired_page_flip_events.record(device_id, crtc_id);
        }
        Ok(())
    }

    /// Disables every presenter belonging to one DRM device.
    ///
    /// Presenters remain registered if any disable operation fails. Callers
    /// must not release their GBM/GLES/DRM dependencies until this succeeds.
    pub(crate) fn disable_device(&mut self, device_id: u64) -> Result<(), String> {
        let mut errors = Vec::new();
        let mut retired_events = Vec::new();
        for (output_id, presenter) in self.outputs.iter_mut() {
            if ((*output_id >> 32) as u64) != device_id {
                continue;
            }
            let had_pending_frame = presenter.has_pending_frame();
            let crtc_id = u32::from(presenter.crtc());
            match presenter.disable() {
                Ok(()) if had_pending_frame => retired_events.push((device_id, crtc_id)),
                Ok(()) => {}
                Err(error) => errors.push(format!("output {output_id}: {error}")),
            }
        }
        for (device_id, crtc_id) in retired_events {
            self.retired_page_flip_events.record(device_id, crtc_id);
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
        let mut retired_events = Vec::new();
        for (output_id, presenter) in self.outputs.iter_mut() {
            let had_pending_frame = presenter.has_pending_frame();
            let device_id = (*output_id >> 32) as u64;
            let crtc_id = u32::from(presenter.crtc());
            match presenter.disable() {
                Ok(()) if had_pending_frame => retired_events.push((device_id, crtc_id)),
                Ok(()) => {}
                Err(error) => errors.push(format!("output {output_id}: {error}")),
            }
        }
        for (device_id, crtc_id) in retired_events {
            self.retired_page_flip_events.record(device_id, crtc_id);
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
    use super::RetiredPageFlipEvents;

    #[test]
    fn stale_page_flip_debt_is_consumed_before_a_reused_crtc() {
        let mut events = RetiredPageFlipEvents::default();
        events.record(7, 3);

        assert!(events.consume(7, 3));
        assert!(!events.consume(7, 3));
    }

    #[test]
    fn stale_page_flip_debt_is_scoped_to_device_and_crtc() {
        let mut events = RetiredPageFlipEvents::default();
        events.record(7, 3);

        assert!(!events.consume(8, 3));
        assert!(!events.consume(7, 4));
        assert!(events.consume(7, 3));
    }

    #[test]
    fn multiple_disabled_frames_keep_independent_event_debt() {
        let mut events = RetiredPageFlipEvents::default();
        events.record(7, 3);
        events.record(7, 3);

        assert!(events.consume(7, 3));
        assert!(events.consume(7, 3));
        assert!(!events.consume(7, 3));
    }

    #[test]
    fn physical_device_removal_clears_only_its_retired_events() {
        let mut events = RetiredPageFlipEvents::default();
        events.record(7, 3);
        events.record(8, 3);

        events.forget_device(7);

        assert!(!events.consume(7, 3));
        assert!(events.consume(8, 3));
    }
}
