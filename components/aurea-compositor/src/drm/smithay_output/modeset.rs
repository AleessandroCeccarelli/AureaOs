// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Native KMS mode selection, staging and rollback for a Smithay output.

use super::{NativeDrmCompositor, SmithayDrmOutput};

/// Owns the native timing catalogue and the rollback target for one output.
pub(super) struct KmsModeTransition {
    native_modes: Vec<(
        crate::drm::output::DrmModeInfo,
        smithay::reexports::drm::control::Mode,
    )>,
    staged_previous_mode: Option<smithay::reexports::drm::control::Mode>,
}

impl KmsModeTransition {
    pub(super) fn new(
        native_modes: Vec<(
            crate::drm::output::DrmModeInfo,
            smithay::reexports::drm::control::Mode,
        )>,
    ) -> Self {
        Self {
            native_modes,
            staged_previous_mode: None,
        }
    }

    fn resolve_mode(
        &self,
        compositor: &NativeDrmCompositor,
        width: u32,
        height: u32,
        refresh_millihz: u32,
    ) -> Result<Option<smithay::reexports::drm::control::Mode>, String> {
        let current = compositor.current_mode();
        if self.native_modes.iter().any(|(info, native)| {
            *native == current
                && info.width() == width
                && info.height() == height
                && info.refresh_millihz() == refresh_millihz
        }) {
            return Ok(None);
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
        Ok((current != native).then_some(native))
    }

    /// Checks a logical mode without changing the active KMS mode or swapchain.
    pub(super) fn validate_mode(
        &self,
        compositor: &NativeDrmCompositor,
        width: u32,
        height: u32,
        refresh_millihz: u32,
    ) -> Result<(), String> {
        self.resolve_mode(compositor, width, height, refresh_millihz)
            .map(|_| ())
    }

    fn ensure_mode(
        &mut self,
        compositor: &mut NativeDrmCompositor,
        frame_pending: bool,
        width: u32,
        height: u32,
        refresh_millihz: u32,
    ) -> Result<bool, String> {
        let current = compositor.current_mode();
        let Some(native) = self.resolve_mode(compositor, width, height, refresh_millihz)? else {
            return Ok(false);
        };
        if frame_pending || self.staged_previous_mode.is_some() {
            return Err(
                "cannot stage a mode change while a frame or previous mode change is pending"
                    .into(),
            );
        }
        compositor
            .use_mode(native)
            .map_err(|error| format!("Smithay KMS mode change failed: {error}"))?;
        compositor.reset_buffers();
        self.staged_previous_mode = Some(current);
        Ok(true)
    }

    fn abort(
        &mut self,
        compositor: &mut NativeDrmCompositor,
        frame_pending: bool,
    ) -> Result<(), String> {
        if frame_pending {
            return Err("cannot roll back a mode while a KMS frame is pending".into());
        }
        let Some(previous) = self.staged_previous_mode else {
            return Ok(());
        };
        compositor.use_mode(previous).map_err(|error| {
            format!(
                "Smithay failed to restore the previous KMS mode after an abandoned change: {error}"
            )
        })?;
        compositor.reset_buffers();
        self.staged_previous_mode = None;
        Ok(())
    }

    /// Returns whether this output still has a rollback target for a staged mode.
    pub(super) fn has_staged_mode(&self) -> bool {
        self.staged_previous_mode.is_some()
    }

    /// Retains the rollback target until the owning display transaction commits.
    ///
    /// A page flip completing is only a per-output milestone. For a multi-output
    /// configuration, another CRTC may still fail before the complete batch is
    /// ready to publish, so completion alone must not make this transition final.
    pub(super) fn frame_completed(&mut self) {}

    /// Finalizes a staged mode after the complete display transaction succeeds.
    pub(super) fn commit(&mut self) {
        self.staged_previous_mode = None;
    }
}

impl SmithayDrmOutput {
    /// Applies the logical output mode to the native KMS timing before rendering.
    /// Ambiguous logical-to-native mappings are rejected rather than guessed.
    pub fn ensure_mode(
        &mut self,
        width: u32,
        height: u32,
        refresh_millihz: u32,
    ) -> Result<bool, String> {
        self.mode_transition.ensure_mode(
            &mut self.compositor,
            self.frame_pending,
            width,
            height,
            refresh_millihz,
        )
    }

    /// Validates a requested logical mode without changing KMS state.
    pub fn validate_mode(
        &self,
        width: u32,
        height: u32,
        refresh_millihz: u32,
    ) -> Result<(), String> {
        self.mode_transition
            .validate_mode(&self.compositor, width, height, refresh_millihz)
    }

    /// Commits the staged mode after the complete display transaction succeeds.
    pub fn commit_staged_mode(&mut self) {
        self.mode_transition.commit();
    }

    /// Aborts a staged mode before KMS accepts a frame in that mode.
    pub fn abort_staged_mode(&mut self) -> Result<(), String> {
        self.mode_transition
            .abort(&mut self.compositor, self.frame_pending)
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
