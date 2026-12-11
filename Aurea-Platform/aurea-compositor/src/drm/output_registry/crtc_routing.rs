// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! crtc routing operations for the Smithay output registry.

use super::*;

impl SmithayOutputRegistry {
    pub(crate) fn owns_crtc(
        &self,
        node: smithay::backend::drm::DrmNode,
        crtc: crtc::Handle,
    ) -> bool {
        let device_id = node.dev_id();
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
        let device_id = node.dev_id();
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
        let device_id = node.dev_id();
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
}
