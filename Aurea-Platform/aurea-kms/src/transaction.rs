// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Transaction state for one output's KMS mode change.

use aurea_drm::{DrmConnectorId, DrmCrtcId, DrmDisplayMode, DrmFramebufferId};

/// Observable phase of a staged KMS mode change.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KmsModePhase {
    Prepared,
    Applied,
    FirstFrameQueued,
    Confirmed,
    RollbackRequired,
    RolledBack,
}

/// Errors from invalid mode-transaction transitions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KmsTransactionError {
    AlreadyStaged,
    NotStaged,
    FrameNotQueued,
    CannotCommit,
}

/// AureaOS-owned description of one output mode transaction.
///
/// The platform executor applies the atomic request; this object records
/// intent and confirmation. It does not own DRM file descriptors or ioctls.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KmsModeTransaction {
    connector: DrmConnectorId,
    crtc: DrmCrtcId,
    previous: DrmDisplayMode,
    requested: DrmDisplayMode,
    phase: KmsModePhase,
    previous_framebuffer: Option<DrmFramebufferId>,
}

impl KmsModeTransaction {
    pub fn prepare(
        connector: DrmConnectorId,
        crtc: DrmCrtcId,
        previous: DrmDisplayMode,
        requested: DrmDisplayMode,
        previous_framebuffer: Option<DrmFramebufferId>,
    ) -> Result<Self, KmsTransactionError> {
        if previous == requested {
            return Err(KmsTransactionError::CannotCommit);
        }
        Ok(Self {
            connector,
            crtc,
            previous,
            requested,
            phase: KmsModePhase::Prepared,
            previous_framebuffer,
        })
    }

    pub const fn connector(&self) -> DrmConnectorId {
        self.connector
    }
    pub const fn crtc(&self) -> DrmCrtcId {
        self.crtc
    }
    pub const fn previous_mode(&self) -> DrmDisplayMode {
        self.previous
    }
    pub const fn requested_mode(&self) -> DrmDisplayMode {
        self.requested
    }
    pub const fn phase(&self) -> KmsModePhase {
        self.phase
    }
    pub const fn previous_framebuffer(&self) -> Option<DrmFramebufferId> {
        self.previous_framebuffer
    }

    /// Records that the platform accepted the atomic modeset request.
    pub fn applied(&mut self) -> Result<(), KmsTransactionError> {
        if self.phase != KmsModePhase::Prepared {
            return Err(KmsTransactionError::NotStaged);
        }
        self.phase = KmsModePhase::Applied;
        Ok(())
    }

    /// Records submission of the first frame rendered at the requested mode.
    pub fn first_frame_queued(&mut self) -> Result<(), KmsTransactionError> {
        if self.phase != KmsModePhase::Applied {
            return Err(KmsTransactionError::NotStaged);
        }
        self.phase = KmsModePhase::FirstFrameQueued;
        Ok(())
    }

    /// Confirms the new mode only after its first page-flip completion.
    pub fn page_flip_completed(&mut self) -> Result<(), KmsTransactionError> {
        if self.phase != KmsModePhase::FirstFrameQueued {
            return Err(KmsTransactionError::FrameNotQueued);
        }
        self.phase = KmsModePhase::Confirmed;
        Ok(())
    }

    /// Marks an unconfirmed transaction for rollback after a platform failure.
    pub fn require_rollback(&mut self) -> bool {
        if self.phase == KmsModePhase::Confirmed
            || self.phase == KmsModePhase::RollbackRequired
            || self.phase == KmsModePhase::RolledBack
        {
            return false;
        }
        self.phase = KmsModePhase::RollbackRequired;
        true
    }

    /// Completes rollback after the platform restored the previous mode.
    pub fn rollback_completed(&mut self) -> Result<(), KmsTransactionError> {
        if self.phase != KmsModePhase::RollbackRequired {
            return Err(KmsTransactionError::NotStaged);
        }
        self.phase = KmsModePhase::RolledBack;
        Ok(())
    }

    pub const fn is_rolled_back(&self) -> bool {
        matches!(self.phase, KmsModePhase::RolledBack)
    }

    pub const fn is_confirmed(&self) -> bool {
        matches!(self.phase, KmsModePhase::Confirmed)
    }
}

#[cfg(test)]
#[path = "../tests/unit/transaction_tests.rs"]
mod tests;
