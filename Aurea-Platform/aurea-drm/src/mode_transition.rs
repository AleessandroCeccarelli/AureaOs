// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Hardware-independent state machine for transactional DRM mode changes.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StagedFrameProgress {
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
pub enum EmptyFrameAction {
    NoModeChange,
    Rollback,
    KeepStaged,
}

/// Tracks one output's staged mode and the first frame that confirms it.
///
/// The service owns transaction state only. The platform adapter performs
/// actual KMS mode changes and supplies the restore operation.
#[derive(Debug)]
pub struct ModeTransitionState<M> {
    staged: Option<StagedMode<M>>,
}

impl<M> Default for ModeTransitionState<M> {
    fn default() -> Self {
        Self { staged: None }
    }
}

impl<M: Copy> ModeTransitionState<M> {
    /// Records a mode change only after the platform operation succeeds.
    pub fn stage<E>(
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

    /// Records acceptance of the first frame for the staged mode.
    pub fn frame_queued(&mut self) {
        if let Some(staged) = self.staged.as_mut()
            && staged.frame == StagedFrameProgress::NotSubmitted
        {
            staged.frame = StagedFrameProgress::Submitted;
        }
    }

    /// Records completion only after a frame was successfully queued.
    pub fn frame_completed(&mut self) -> bool {
        let Some(staged) = self.staged.as_mut() else {
            return false;
        };
        if staged.frame != StagedFrameProgress::Submitted {
            return false;
        }
        staged.frame = StagedFrameProgress::Completed;
        true
    }

    /// Determines whether an empty render requires rollback.
    pub fn empty_frame_action(&self) -> EmptyFrameAction {
        match self.staged.map(|staged| staged.frame) {
            None => EmptyFrameAction::NoModeChange,
            Some(StagedFrameProgress::NotSubmitted) => EmptyFrameAction::Rollback,
            Some(StagedFrameProgress::Submitted | StagedFrameProgress::Completed) => {
                EmptyFrameAction::KeepStaged
            }
        }
    }

    /// Restores the previous mode and clears state only on success.
    pub fn restore<E>(&mut self, restore_mode: impl FnOnce(M) -> Result<(), E>) -> Result<bool, E> {
        let Some(staged) = self.staged else {
            return Ok(false);
        };
        restore_mode(staged.previous)?;
        self.staged = None;
        Ok(true)
    }

    /// Commits only after the confirming frame completed.
    pub fn commit(&mut self) -> bool {
        if !self.is_completed() {
            return false;
        }
        self.staged.take().is_some()
    }

    pub fn is_staged(&self) -> bool {
        self.staged.is_some()
    }

    pub fn is_completed(&self) -> bool {
        self.staged
            .is_some_and(|staged| staged.frame == StagedFrameProgress::Completed)
    }
}

#[cfg(test)]
#[path = "../tests/unit/mode_transition_tests.rs"]
mod tests;
