// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Native KMS mode selection, staging and rollback for a Smithay output.

use super::{NativeDrmCompositor, SmithayDrmOutput};

use aurea_drm::{EmptyFrameAction, ModeTransitionState};

/// Owns the native timing catalogue and the rollback target for one output.
pub(super) struct KmsModeTransition {
    native_modes: Vec<(
        crate::drm::output::DrmModeInfo,
        smithay::reexports::drm::control::Mode,
    )>,
    state: ModeTransitionState<smithay::reexports::drm::control::Mode>,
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
            state: ModeTransitionState::default(),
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
        if frame_pending || self.state.is_staged() {
            return Err(
                "cannot stage a mode change while a frame or previous mode change is pending"
                    .into(),
            );
        }
        self.state.stage(current, || {
            compositor
                .use_mode(native)
                .map_err(|error| format!("Smithay KMS mode change failed: {error}"))?;
            // Smithay 0.7.0::DrmCompositor::use_mode already resizes the
            // primary swapchain to the new mode. Resetting it again here
            // needlessly discards that freshly sized swapchain and forces a
            // second buffer allocation before the first frame can be queued.
            Ok::<(), String>(())
        })?;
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
        self.state
            .restore(|previous| {
                compositor.use_mode(previous).map_err(|error| {
                    format!(
                        "Smithay failed to restore the previous KMS mode after an abandoned change: {error}"
                    )
                })?;
                // use_mode() resizes Smithay's swapchain on rollback too.
                // Do not immediately discard the restored swapchain.
                Ok::<(), String>(())
            })?;
        Ok(())
    }

    /// Returns whether this output still has a rollback target for a staged mode.
    pub(super) fn has_staged_mode(&self) -> bool {
        self.state.is_staged()
    }

    /// Records that Smithay accepted a frame for KMS submission.
    pub(super) fn frame_queued(&mut self) {
        self.state.frame_queued();
    }

    /// Records a matching VBlank-confirmed frame without committing the batch.
    pub(super) fn frame_completed(&mut self) -> bool {
        self.state.frame_completed()
    }

    /// Returns whether an empty render is safe to skip or requires rollback.
    pub(super) fn empty_frame_action(&self) -> EmptyFrameAction {
        self.state.empty_frame_action()
    }

    /// Finalizes a staged mode after the complete display transaction succeeds.
    pub(super) fn commit(&mut self) {
        self.state.commit();
    }

    pub(super) fn can_commit(&self) -> bool {
        self.state.is_completed()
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
    pub fn commit_staged_mode(&mut self) -> bool {
        if self.frame_pending || !self.mode_transition.can_commit() {
            return false;
        }
        self.mode_transition.commit();
        !self.mode_transition.has_staged_mode()
    }

    pub fn can_commit_staged_mode(&self) -> bool {
        !self.frame_pending && self.mode_transition.can_commit()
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
}

