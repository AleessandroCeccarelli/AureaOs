// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Native KMS mode selection, staging and rollback for a Smithay output.

use super::{NativeDrmCompositor, SmithayDrmOutput};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum StagedFrameProgress {
    NotSubmitted,
    Submitted,
    Completed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct StagedMode<M> {
    previous: M,
    frame: StagedFrameProgress,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum EmptyFrameAction {
    NoModeChange,
    Rollback,
    KeepStaged,
}

/// Owns the logical part of one output's physical KMS mode transition.
///
/// Submission and completion are separate events: queueing a frame only moves
/// the transition to `Submitted`; the matching DRM VBlank moves it to
/// `Completed`. The latter state is retained until the complete display batch
/// is published or rolled back.
#[derive(Debug)]
struct StagedModeState<M> {
    staged: Option<StagedMode<M>>,
}

impl<M> Default for StagedModeState<M> {
    fn default() -> Self {
        Self { staged: None }
    }
}

impl<M: Copy> StagedModeState<M> {
    fn stage<E>(
        &mut self,
        previous: M,
        apply_mode: impl FnOnce() -> Result<(), E>,
    ) -> Result<(), E> {
        apply_mode()?;
        self.staged = Some(StagedMode {
            previous,
            frame: StagedFrameProgress::NotSubmitted,
        });
        Ok(())
    }

    fn frame_queued(&mut self) {
        if let Some(staged) = self.staged.as_mut()
            && staged.frame == StagedFrameProgress::NotSubmitted
        {
            staged.frame = StagedFrameProgress::Submitted;
        }
    }

    /// Records only a completion that follows a successfully queued frame.
    fn frame_completed(&mut self) -> bool {
        let Some(staged) = self.staged.as_mut() else {
            return false;
        };
        if staged.frame != StagedFrameProgress::Submitted {
            return false;
        }
        staged.frame = StagedFrameProgress::Completed;
        true
    }

    fn empty_frame_action(&self) -> EmptyFrameAction {
        match self.staged.map(|staged| staged.frame) {
            None => EmptyFrameAction::NoModeChange,
            Some(StagedFrameProgress::NotSubmitted) => EmptyFrameAction::Rollback,
            Some(StagedFrameProgress::Submitted | StagedFrameProgress::Completed) => {
                EmptyFrameAction::KeepStaged
            }
        }
    }

    fn restore<E>(&mut self, restore_mode: impl FnOnce(M) -> Result<(), E>) -> Result<bool, E> {
        let Some(staged) = self.staged else {
            return Ok(false);
        };
        restore_mode(staged.previous)?;
        self.staged = None;
        Ok(true)
    }

    fn commit(&mut self) -> bool {
        if !self.is_completed() {
            return false;
        }
        self.staged.take().is_some()
    }

    fn is_staged(&self) -> bool {
        self.staged.is_some()
    }

    fn is_completed(&self) -> bool {
        self.staged
            .is_some_and(|staged| staged.frame == StagedFrameProgress::Completed)
    }
}

/// Owns the native timing catalogue and the rollback target for one output.
pub(super) struct KmsModeTransition {
    native_modes: Vec<(
        crate::drm::output::DrmModeInfo,
        smithay::reexports::drm::control::Mode,
    )>,
    state: StagedModeState<smithay::reexports::drm::control::Mode>,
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
            state: StagedModeState::default(),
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



#[cfg(test)]
#[path = "../../../tests/unit/drm_modeset.rs"]
mod tests;
