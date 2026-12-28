// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Correlates kernel page-flip events with AureaOS presentation submissions.

use std::{collections::HashMap, time::Duration};

use crate::{KmsGenerationAuthority, KmsGenerationError, KmsKernelEvent, KmsPresentationTargetId, KmsSubmissionToken};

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
mod tests {
    use super::*;

    fn submission(token: u64, crtc_id: u32) -> KmsPendingSubmission {
        KmsPendingSubmission {
            token: KmsSubmissionToken::from_kernel_user_data(token).unwrap(),
            device_generation: 3,
            output_id: 55,
            output_generation: 8,
            presentation_target: KmsPresentationTargetId::from_raw(22).unwrap(),
            presentation_target_generation: 4,
            crtc_id,
            submission_sequence: 101,
        }
    }

    #[test]
    fn token_router_completes_only_the_exact_echoed_token() {
        let mut router = KmsTokenPageFlipRouter::new();
        let pending = submission(0xfeed_beef_1234_5678, 7);
        router.register_submission(pending).unwrap();
        let completion = router
            .route(KmsKernelEvent::PageFlip {
                user_data: pending.token.raw(),
                crtc_id: 7,
                frame_sequence: 900,
                timestamp: Duration::from_millis(16),
            })
            .unwrap()
            .unwrap();
        assert_eq!(completion.submission, pending);
        assert_eq!(completion.kernel_frame_sequence, 900);
        assert_eq!(router.pending_count(), 0);
    }

    #[test]
    fn unknown_token_does_not_consume_a_different_pending_submission() {
        let mut router = KmsTokenPageFlipRouter::new();
        let pending = submission(10, 7);
        router.register_submission(pending).unwrap();
        assert_eq!(
            router.route(KmsKernelEvent::PageFlip {
                user_data: 11,
                crtc_id: 7,
                frame_sequence: 1,
                timestamp: Duration::ZERO,
            }),
            Err(KmsTokenRouteError::UnknownToken)
        );
        assert_eq!(router.pending(pending.token), Some(pending));
    }

    #[test]
    fn crtc_mismatch_does_not_consume_token_or_pending_record() {
        let mut router = KmsTokenPageFlipRouter::new();
        let pending = submission(10, 7);
        router.register_submission(pending).unwrap();
        assert_eq!(
            router.route(KmsKernelEvent::PageFlip {
                user_data: 10,
                crtc_id: 8,
                frame_sequence: 1,
                timestamp: Duration::ZERO,
            }),
            Err(KmsTokenRouteError::CrtcMismatch {
                expected: 7,
                actual: 8
            })
        );
        assert_eq!(router.pending(pending.token), Some(pending));
    }

    #[test]
    fn duplicate_and_zero_tokens_are_rejected_without_losing_existing_route() {
        let mut router = KmsTokenPageFlipRouter::new();
        let pending = submission(10, 7);
        router.register_submission(pending).unwrap();
        assert_eq!(
            router.register_submission(pending),
            Err(KmsTokenRouteError::DuplicateToken)
        );
        assert_eq!(
            router.route(KmsKernelEvent::PageFlip {
                user_data: 0,
                crtc_id: 7,
                frame_sequence: 1,
                timestamp: Duration::ZERO,
            }),
            Err(KmsTokenRouteError::ZeroToken)
        );
        assert_eq!(router.pending(pending.token), Some(pending));
    }

    #[test]
    fn token_router_rejects_second_pending_submission_for_same_crtc() {
        let mut router = KmsTokenPageFlipRouter::new();
        router.register_submission(submission(10, 7)).unwrap();
        assert_eq!(
            router.register_submission(submission(11, 7)),
            Err(KmsTokenRouteError::CrtcAlreadyPending { crtc_id: 7 })
        );
        assert_eq!(router.pending_count(), 1);
    }

    #[test]
    fn vblank_does_not_consume_token_router_entry() {
        let mut router = KmsTokenPageFlipRouter::new();
        let pending = submission(10, 7);
        router.register_submission(pending).unwrap();
        assert_eq!(
            router
                .route(KmsKernelEvent::Vblank {
                    user_data: 10,
                    crtc_id: 7,
                    frame_sequence: 1,
                    timestamp: Duration::ZERO,
                })
                .unwrap(),
            None
        );
        assert_eq!(router.pending(pending.token), Some(pending));
    }

    #[test]
    fn page_flip_is_correlated_to_aurea_submission_not_kernel_counter() {
        let mut router = KmsPageFlipRouter::new();
        router.register_submission(7, 42).unwrap();
        let completion = router
            .route(KmsKernelEvent::PageFlip {
                user_data: 0,
                crtc_id: 7,
                frame_sequence: 9001,
                timestamp: Duration::from_millis(12),
            })
            .unwrap()
            .unwrap();
        assert_eq!(completion.submission_sequence, 42);
        assert_eq!(completion.kernel_frame_sequence, 9001);
        assert_eq!(router.pending_count(), 0);
    }

    #[test]
    fn duplicate_submission_on_one_crtc_is_rejected() {
        let mut router = KmsPageFlipRouter::new();
        router.register_submission(7, 1).unwrap();
        assert_eq!(
            router.register_submission(7, 2),
            Err(KmsPageFlipRouteError::AlreadyPending { crtc_id: 7 })
        );
    }

    #[test]
    fn event_without_matching_submission_is_not_accepted() {
        let mut router = KmsPageFlipRouter::new();
        assert_eq!(
            router.route(KmsKernelEvent::PageFlip {
                user_data: 0,
                crtc_id: 8,
                frame_sequence: 1,
                timestamp: Duration::ZERO,
            }),
            Err(KmsPageFlipRouteError::NoPendingSubmission { crtc_id: 8 })
        );
    }

    #[test]
    fn stale_cleanup_cannot_cancel_a_newer_submission() {
        let mut router = KmsPageFlipRouter::new();
        router.register_submission(7, 10).unwrap();
        assert_eq!(router.cancel_submission(7, 10), Ok(()));
        router.register_submission(7, 11).unwrap();

        assert_eq!(
            router.cancel_submission(7, 10),
            Err(KmsPageFlipRouteError::NoPendingSubmission { crtc_id: 7 })
        );
        assert_eq!(router.pending_count(), 1);
        assert_eq!(router.cancel_crtc(7), Some(11));
    }

    #[test]
    fn vblank_does_not_consume_page_flip_submission() {
        let mut router = KmsPageFlipRouter::new();
        router.register_submission(7, 1).unwrap();
        assert_eq!(
            router
                .route(KmsKernelEvent::Vblank {
                    user_data: 0,
                    crtc_id: 7,
                    frame_sequence: 2,
                    timestamp: Duration::ZERO,
                })
                .unwrap(),
            None
        );
        assert_eq!(router.pending_count(), 1);
    }
}
