// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! invalidation operations for the Smithay output registry.

use super::*;

impl SmithayOutputRegistry {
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
}
