// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Correlates kernel page-flip events with AureaOS presentation submissions.

use std::{collections::HashMap, time::Duration};

use crate::{
    KmsGenerationAuthority, KmsGenerationError, KmsKernelEvent, KmsPresentationTargetId,
    KmsSubmissionToken,
};

/// A page-flip completion correlated to one AureaOS submission.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KmsPageFlipCompletion {
    pub crtc_id: u32,
    pub submission_sequence: u64,
    pub kernel_frame_sequence: u32,
    pub timestamp: Duration,
}

/// Errors from page-flip event correlation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KmsPageFlipRouteError {
    AlreadyPending { crtc_id: u32 },
    NoPendingSubmission { crtc_id: u32 },
    NotPageFlip,
    Generation(KmsGenerationError),
}

/// One outstanding AureaOS presentation per CRTC.
///
/// Kernel frame counters are driver/kernel metadata, not AureaOS submission
/// IDs. The router preserves that distinction and correlates by the CRTC
/// whose atomic commit requested PAGE_FLIP_EVENT.
#[derive(Debug, Default)]
pub struct KmsPageFlipRouter {
    pending: HashMap<u32, u64>,
}

impl KmsPageFlipRouter {
    pub fn new() -> Self {
        Self::default()
    }

    /// Records a submission after the kernel accepted its nonblocking commit.
    pub fn register_submission(
        &mut self,
        crtc_id: u32,
        submission_sequence: u64,
    ) -> Result<(), KmsPageFlipRouteError> {
        if self.pending.contains_key(&crtc_id) {
            return Err(KmsPageFlipRouteError::AlreadyPending { crtc_id });
        }
        self.pending.insert(crtc_id, submission_sequence);
        Ok(())
    }

    /// Returns the currently routed AureaOS sequence without consuming it.
    ///
    /// Coordinators use this to verify that their output lifecycle still owns
    /// the same submission before an event is removed from the routing table.
    pub fn pending_sequence(&self, crtc_id: u32) -> Option<u64> {
        self.pending.get(&crtc_id).copied()
    }

    /// Consumes a page-flip event and returns its matching AureaOS sequence.
    ///
    /// Vblank and unknown events are not consumed by this router.
    pub fn route(
        &mut self,
        event: KmsKernelEvent,
    ) -> Result<Option<KmsPageFlipCompletion>, KmsPageFlipRouteError> {
        match event {
            KmsKernelEvent::PageFlip {
                crtc_id,
                frame_sequence,
                timestamp,
                ..
            } => {
                let submission_sequence = self
                    .pending
                    .remove(&crtc_id)
                    .ok_or(KmsPageFlipRouteError::NoPendingSubmission { crtc_id })?;
                Ok(Some(KmsPageFlipCompletion {
                    crtc_id,
                    submission_sequence,
                    kernel_frame_sequence: frame_sequence,
                    timestamp,
                }))
            }
            KmsKernelEvent::Vblank { .. } | KmsKernelEvent::Unknown { .. } => Ok(None),
        }
    }

    /// Cancels a submission only if the CRTC still owns that exact sequence.
    ///
    /// Hot-unplug and session teardown may race with deferred recovery. A
    /// stale cleanup request must not erase a newer frame submitted after the
    /// CRTC was reinitialized.
    pub fn cancel_submission(
        &mut self,
        crtc_id: u32,
        submission_sequence: u64,
    ) -> Result<(), KmsPageFlipRouteError> {
        match self.pending.get(&crtc_id).copied() {
            Some(current) if current == submission_sequence => {
                self.pending.remove(&crtc_id);
                Ok(())
            }
            Some(_) => Err(KmsPageFlipRouteError::NoPendingSubmission { crtc_id }),
            None => Err(KmsPageFlipRouteError::NoPendingSubmission { crtc_id }),
        }
    }

    /// Cancels whichever submission currently belongs to a CRTC after the
    /// caller has already established that scanout is disabled.
    pub fn cancel_crtc(&mut self, crtc_id: u32) -> Option<u64> {
        self.pending.remove(&crtc_id)
    }

    pub fn pending_count(&self) -> usize {
        self.pending.len()
    }
}

/// Immutable ownership record for one token-correlated atomic submission.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KmsPendingSubmission {
    pub token: KmsSubmissionToken,
    pub device_generation: u64,
    pub output_id: u128,
    pub output_generation: u64,
    pub presentation_target: KmsPresentationTargetId,
    pub presentation_target_generation: u64,
    pub crtc_id: u32,
    pub submission_sequence: u64,
}

/// Completion produced only by an exact kernel-echoed submission token.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KmsTokenPageFlipCompletion {
    pub submission: KmsPendingSubmission,
    pub kernel_frame_sequence: u32,
    pub timestamp: Duration,
}

/// Errors from exact-token event correlation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KmsTokenRouteError {
    ZeroToken,
    DuplicateToken,
    CrtcAlreadyPending { crtc_id: u32 },
    UnknownToken,
    CrtcMismatch { expected: u32, actual: u32 },
    Generation(KmsGenerationError),
    NotPageFlip,
}

/// Token-first router. The CRTC index is only an admission guard and a
/// cross-check; it is never used to identify which submission an event retires.
#[derive(Debug, Default)]
pub struct KmsTokenPageFlipRouter {
    pending: HashMap<KmsSubmissionToken, KmsPendingSubmission>,
    by_crtc: HashMap<u32, KmsSubmissionToken>,
}

impl KmsTokenPageFlipRouter {
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers a provisional submission before ioctl on the serialized owner thread. The caller must cancel this exact token if ioctl rejects the request.
    pub fn register_submission(
        &mut self,
        submission: KmsPendingSubmission,
    ) -> Result<(), KmsTokenRouteError> {
        if submission.token.raw() == 0 {
            return Err(KmsTokenRouteError::ZeroToken);
        }
        if self.pending.contains_key(&submission.token) {
            return Err(KmsTokenRouteError::DuplicateToken);
        }
        if self.by_crtc.contains_key(&submission.crtc_id) {
            return Err(KmsTokenRouteError::CrtcAlreadyPending {
                crtc_id: submission.crtc_id,
            });
        }
        self.by_crtc.insert(submission.crtc_id, submission.token);
        self.pending.insert(submission.token, submission);
        Ok(())
    }

    pub fn pending(&self, token: KmsSubmissionToken) -> Option<KmsPendingSubmission> {
        self.pending.get(&token).copied()
    }

    /// A mismatch never consumes either index or the retained submission.
    pub fn route(
        &mut self,
        event: KmsKernelEvent,
    ) -> Result<Option<KmsTokenPageFlipCompletion>, KmsTokenRouteError> {
        match event {
            KmsKernelEvent::PageFlip {
                user_data,
                crtc_id,
                frame_sequence,
                timestamp,
            } => {
                let token = KmsSubmissionToken::from_kernel_user_data(user_data)
                    .ok_or(KmsTokenRouteError::ZeroToken)?;
                let submission = self
                    .pending
                    .get(&token)
                    .copied()
                    .ok_or(KmsTokenRouteError::UnknownToken)?;
                if submission.crtc_id != crtc_id {
                    return Err(KmsTokenRouteError::CrtcMismatch {
                        expected: submission.crtc_id,
                        actual: crtc_id,
                    });
                }
                self.pending.remove(&token);
                self.by_crtc.remove(&crtc_id);
                Ok(Some(KmsTokenPageFlipCompletion {
                    submission,
                    kernel_frame_sequence: frame_sequence,
                    timestamp,
                }))
            }
            KmsKernelEvent::Vblank { .. } | KmsKernelEvent::Unknown { .. } => Ok(None),
        }
    }

    /// Routes a completion only after checking that its device and output
    /// generations still match the active Display/KMS ownership registry.
    ///
    /// The pending record is left untouched if generation validation fails.
    pub fn route_validated(
        &mut self,
        event: KmsKernelEvent,
        generations: &KmsGenerationAuthority,
    ) -> Result<Option<KmsTokenPageFlipCompletion>, KmsTokenRouteError> {
        if let KmsKernelEvent::PageFlip { user_data, .. } = &event {
            let token = KmsSubmissionToken::from_kernel_user_data(*user_data)
                .ok_or(KmsTokenRouteError::ZeroToken)?;
            let submission = self
                .pending
                .get(&token)
                .copied()
                .ok_or(KmsTokenRouteError::UnknownToken)?;
            generations
                .validate_submission(&submission)
                .map_err(KmsTokenRouteError::Generation)?;
        }
        self.route(event)
    }

    /// Cancels only the exact token and CRTC pair after a confirmed teardown
    /// boundary; it is not an event-completion substitute.
    pub fn cancel_submission(
        &mut self,
        token: KmsSubmissionToken,
        crtc_id: u32,
    ) -> Result<KmsPendingSubmission, KmsTokenRouteError> {
        let submission = self
            .pending
            .get(&token)
            .copied()
            .ok_or(KmsTokenRouteError::UnknownToken)?;
        if submission.crtc_id != crtc_id {
            return Err(KmsTokenRouteError::CrtcMismatch {
                expected: submission.crtc_id,
                actual: crtc_id,
            });
        }
        self.pending.remove(&token);
        self.by_crtc.remove(&crtc_id);
        Ok(submission)
    }

    /// Returns a stable snapshot of every submission still owned by this router.
    pub fn pending_submissions(&self) -> Vec<KmsPendingSubmission> {
        let mut submissions = self.pending.values().copied().collect::<Vec<_>>();
        submissions.sort_by_key(|submission| (submission.crtc_id, submission.token.raw()));
        submissions
    }

    /// Drains pending submissions only after the device event stream has been
    /// quiesced and permanently detached. This does not confirm scanout disable
    /// and does not authorize framebuffer retirement by itself.
    pub fn cancel_all_after_event_stream_teardown(&mut self) -> Vec<KmsPendingSubmission> {
        let mut submissions = std::mem::take(&mut self.pending)
            .into_values()
            .collect::<Vec<_>>();
        self.by_crtc.clear();
        submissions.sort_by_key(|submission| (submission.crtc_id, submission.token.raw()));
        submissions
    }

    pub fn pending_count(&self) -> usize {
        self.pending.len()
    }
}
#[cfg(test)]
#[path = "../../tests/unit/events_router_tests.rs"]
mod tests;
