// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Native KMS mode selection, staging and rollback for a Smithay output.

use super::SmithayDrmOutput;

impl SmithayDrmOutput {
    /// Applies the logical output mode to the native KMS timing before rendering.
    /// Ambiguous logical-to-native mappings are rejected rather than guessed.
    pub fn ensure_mode(
        &mut self,
        width: u32,
        height: u32,
        refresh_millihz: u32,
    ) -> Result<(), String> {
        let current = self.compositor.current_mode();

        // Logical output modes intentionally collapse duplicate timings.
        // If the requested logical mode already corresponds to the active
        // native timing, keep it instead of rejecting an otherwise harmless
        // refresh because the monitor also advertises equivalent timings.
        if self.native_modes.iter().any(|(info, native)| {
            *native == current
                && info.width() == width
                && info.height() == height
                && info.refresh_millihz() == refresh_millihz
        }) {
            return Ok(());
        }

        let mut matches = self.native_modes.iter().filter(|(info, _)| {
            info.width() == width
                && info.height() == height
                && info.refresh_millihz() == refresh_millihz
        });
        let native = matches.next().map(|(_, mode)| *mode).ok_or_else(|| {
            format!(
                "no native DRM timing matches requested mode {width}x{height}@{refresh_millihz}mHz"
            )
        })?;
        if matches.next().is_some() {
            return Err(format!(
                "logical mode {width}x{height}@{refresh_millihz}mHz maps to multiple native DRM timings"
            ));
        }
        if current != native {
            if self.frame_pending || self.staged_previous_mode.is_some() {
                return Err(
                    "cannot stage a mode change while a frame or previous mode change is pending"
                        .into(),
                );
            }
            let previous = current;
            self.use_mode(native)?;
            self.compositor.reset_buffers();
            self.staged_previous_mode = Some(previous);
        }
        Ok(())
    }

    /// Aborts a staged mode before KMS accepts a frame in that mode.
    pub fn abort_staged_mode(&mut self) -> Result<(), String> {
        if self.frame_pending {
            return Err("cannot roll back a mode while a KMS frame is pending".into());
        }
        let Some(previous) = self.staged_previous_mode else {
            return Ok(());
        };
        self.compositor.use_mode(previous).map_err(|error| {
            format!(
                "Smithay failed to restore the previous KMS mode after an abandoned change: {error}"
            )
        })?;
        self.compositor.reset_buffers();
        self.staged_previous_mode = None;
        Ok(())
    }

    pub(super) fn rollback_error(&mut self, original: String) -> String {
        match self.abort_staged_mode() {
            Ok(()) => original,
            Err(rollback) => format!("{original}; mode rollback also failed: {rollback}"),
        }
    }
    /// Stages a native KMS mode and resizes Smithay's GBM swapchain with it.
    pub fn use_mode(&mut self, mode: smithay::reexports::drm::control::Mode) -> Result<(), String> {
        self.compositor
            .use_mode(mode)
            .map_err(|error| format!("Smithay KMS mode change failed: {error}"))
    }
}
