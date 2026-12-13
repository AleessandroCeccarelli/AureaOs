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
mod tests {
    use super::{EmptyFrameAction, StagedFrameProgress, StagedModeState};

    #[test]
    fn failed_mode_change_does_not_create_a_rollback_target() {
        let mut state = StagedModeState::default();
        let result = state.stage(11, || Err("mode change rejected"));

        assert_eq!(result, Err("mode change rejected"));
        assert_eq!(state.empty_frame_action(), EmptyFrameAction::NoModeChange);
        assert!(!state.is_staged());
    }

    #[test]
    fn staged_mode_with_no_submitted_frame_requires_rollback_on_empty_frame() {
        let mut state = StagedModeState::default();
        state.stage(11, || Ok::<_, ()>(())).unwrap();

        assert_eq!(
            state.empty_frame_action(),
            EmptyFrameAction::Rollback,
            "no frame has been submitted to realize the staged mode"
        );
    }

    #[test]
    fn submission_is_not_completion_and_unmatched_completion_is_ignored() {
        let mut state = StagedModeState::default();
        state.stage(11, || Ok::<_, ()>(())).unwrap();

        assert!(!state.frame_completed(), "there is no submitted frame");
        assert_eq!(
            state.empty_frame_action(),
            EmptyFrameAction::Rollback,
            "an unmatched completion must not advance the mode transaction"
        );

        state.frame_queued();
        assert_eq!(
            state.staged.map(|staged| staged.frame),
            Some(StagedFrameProgress::Submitted)
        );
        assert_eq!(
            state.empty_frame_action(),
            EmptyFrameAction::KeepStaged,
            "a submitted frame is still owned by KMS until its VBlank"
        );
    }

    #[test]
    fn confirmed_first_frame_makes_later_empty_frames_nonfatal() {
        let mut state = StagedModeState::default();
        state.stage(11, || Ok::<_, ()>(())).unwrap();
        state.frame_queued();

        assert!(state.frame_completed());
        assert!(!state.frame_completed(), "completion is recorded once");
        assert_eq!(
            state.staged.map(|staged| staged.frame),
            Some(StagedFrameProgress::Completed)
        );
        assert_eq!(state.empty_frame_action(), EmptyFrameAction::KeepStaged);
        assert!(
            state.is_staged(),
            "batch rollback remains possible until commit"
        );
    }

    #[test]
    fn failed_rollback_retains_target_and_successful_retry_clears_it() {
        let mut state = StagedModeState::default();
        state.stage(11, || Ok::<_, ()>(())).unwrap();

        assert_eq!(
            state.restore(|_| Err("restore rejected")),
            Err("restore rejected")
        );
        assert!(
            state.is_staged(),
            "failed restoration must remain retryable"
        );

        let mut restored = None;
        assert_eq!(
            state.restore(|mode| {
                restored = Some(mode);
                Ok::<_, ()>(())
            }),
            Ok(true)
        );
        assert_eq!(restored, Some(11));
        assert!(!state.is_staged());
        assert_eq!(state.restore(|_| Ok::<_, ()>(())), Ok(false));
    }

    #[test]
    fn multi_output_keeps_completed_member_staged_until_batch_commit_or_abort() {
        let mut first_output = StagedModeState::default();
        let mut second_output = StagedModeState::default();
        first_output.stage(11, || Ok::<_, ()>(())).unwrap();
        second_output.stage(22, || Ok::<_, ()>(())).unwrap();

        first_output.frame_queued();
        assert!(first_output.frame_completed());
        assert_eq!(
            first_output.empty_frame_action(),
            EmptyFrameAction::KeepStaged
        );
        assert_eq!(
            second_output.empty_frame_action(),
            EmptyFrameAction::Rollback
        );

        // A failure on the second output still requires restoring both CRTCs;
        // first_output's confirmed page flip did not discard its rollback mode.
        let mut restored = Vec::new();
        assert_eq!(
            first_output.restore(|mode| {
                restored.push(mode);
                Ok::<_, ()>(())
            }),
            Ok(true)
        );
        assert_eq!(
            second_output.restore(|mode| {
                restored.push(mode);
                Ok::<_, ()>(())
            }),
            Ok(true)
        );
        assert_eq!(restored, [11, 22]);
        assert!(!first_output.is_staged());
        assert!(!second_output.is_staged());
    }

    #[test]
    fn commit_requires_confirmed_frame_completion() {
        let mut state = StagedModeState::default();
        state.stage(11, || Ok::<_, ()>(())).unwrap();

        assert!(!state.commit());
        assert!(state.is_staged());

        state.frame_queued();
        assert!(!state.commit());
        assert!(state.is_staged());

        assert!(state.frame_completed());
        assert!(state.commit());
        assert!(!state.is_staged());
    }

    #[test]
    fn duplicate_queue_and_vblank_events_cannot_regress_or_double_complete() {
        let mut state = StagedModeState::default();
        state.stage(11, || Ok::<_, ()>(())).unwrap();
        state.frame_queued();
        state.frame_queued();
        assert_eq!(
            state.staged.map(|staged| staged.frame),
            Some(StagedFrameProgress::Submitted)
        );
        assert!(state.frame_completed());
        assert!(!state.frame_completed());
        state.frame_queued();
        assert_eq!(
            state.staged.map(|staged| staged.frame),
            Some(StagedFrameProgress::Completed)
        );
        assert!(state.commit());
        assert!(!state.commit());
    }

    #[test]
    fn rollback_failure_keeps_original_mode_across_repeated_failures() {
        let mut state = StagedModeState::default();
        state.stage(11, || Ok::<_, ()>(())).unwrap();
        state.frame_queued();
        assert!(state.frame_completed());

        for _ in 0..32 {
            assert_eq!(
                state.restore(|mode| {
                    assert_eq!(mode, 11);
                    Err("simulated device loss")
                }),
                Err("simulated device loss")
            );
            assert!(state.is_staged(), "failed rollback must retain ownership");
            assert!(
                state.is_completed(),
                "rollback failure must not corrupt frame state"
            );
        }

        assert_eq!(
            state.restore(|mode| {
                assert_eq!(mode, 11);
                Ok::<_, ()>(())
            }),
            Ok(true)
        );
        assert!(!state.is_staged());
    }

    #[test]
    fn long_sequence_of_duplicate_and_delayed_kms_events_preserves_invariants() {
        // Deterministic stress of transaction state; no physical DRM device is touched.
        for cycle in 0..10_000_u32 {
            let previous_mode = cycle + 1;
            let mut state = StagedModeState::default();
            state.stage(previous_mode, || Ok::<_, ()>(())).unwrap();

            for _ in 0..(cycle % 7) {
                state.frame_queued();
            }
            let completed = if cycle % 7 != 0 {
                assert!(state.frame_completed());
                assert!(!state.frame_completed());
                true
            } else {
                false
            };

            if cycle % 3 == 0 {
                assert_eq!(
                    state.empty_frame_action(),
                    if completed {
                        EmptyFrameAction::KeepStaged
                    } else {
                        EmptyFrameAction::Rollback
                    }
                );
                assert!(
                    state
                        .restore(|mode| {
                            assert_eq!(mode, previous_mode);
                            Ok::<_, ()>(())
                        })
                        .unwrap()
                );
            } else {
                if !completed {
                    state.frame_queued();
                    assert!(state.frame_completed());
                }
                for _ in 0..3 {
                    assert!(!state.frame_completed());
                    state.frame_queued();
                    assert!(state.is_completed());
                }
                assert!(state.commit());
            }
            assert!(!state.is_staged(), "cycle {cycle} leaked staged mode state");
        }
    }
}
