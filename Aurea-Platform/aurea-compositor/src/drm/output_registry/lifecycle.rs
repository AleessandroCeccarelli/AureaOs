// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! lifecycle operations for the Smithay output registry.

use super::*;

impl SmithayOutputRegistry {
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
            .map_err(|error| format!("output {output_id}: {error}"))?;
        Ok(())
    }

    /// Disables every presenter belonging to one DRM device.
    ///
    /// Presenters remain registered if any disable operation fails. Callers
    /// must not release their GBM/GLES/DRM dependencies until this succeeds.
    pub(crate) fn disable_device(&mut self, device_id: u64) -> Result<(), String> {
        disable_presenters(
            self.outputs
                .iter_mut()
                .filter(|(output_id, _)| ((*output_id >> 32) as u64) == device_id)
                .map(|(output_id, presenter)| (*output_id, presenter)),
            SmithayDrmOutput::disable,
        )
    }

    /// Disables every active KMS output before releasing any presenter resources.
    ///
    /// All presenters remain owned by the registry if any disable operation
    /// fails, so their GBM buffers cannot be dropped while scanout may use them.
    pub(crate) fn disable_all(&mut self) -> Result<(), String> {
        disable_presenters(
            self.outputs
                .iter_mut()
                .map(|(output_id, presenter)| (*output_id, presenter)),
            SmithayDrmOutput::disable,
        )
    }

    pub(crate) fn clear(&mut self) {
        self.staged_mode_batch = None;
        self.awaiting_mode_vblank = None;
        self.invalidated_mode_batch = false;
        self.outputs.clear();
    }
}
}
