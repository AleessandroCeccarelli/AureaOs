// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Correlates kernel page-flip events with AureaOS presentation submissions.

use std::{collections::HashMap, time::Duration};

use crate::KmsKernelEvent;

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
    pub fn new() -> Self { Self::default() }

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
            KmsKernelEvent::PageFlip { crtc_id, frame_sequence, timestamp, .. } => {
                let submission_sequence = self.pending.remove(&crtc_id)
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

    pub fn pending_count(&self) -> usize { self.pending.len() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn page_flip_is_correlated_to_aurea_submission_not_kernel_counter() {
        let mut router = KmsPageFlipRouter::new();
        router.register_submission(7, 42).unwrap();
        let completion = router.route(KmsKernelEvent::PageFlip {
            user_data: 0,
            crtc_id: 7,
            frame_sequence: 9001,
            timestamp: Duration::from_millis(12),
        }).unwrap().unwrap();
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
            router.route(KmsKernelEvent::Vblank {
                user_data: 0,
                crtc_id: 7,
                frame_sequence: 2,
                timestamp: Duration::ZERO,
                user_data: 0,
            }).unwrap(),
            None
        );
        assert_eq!(router.pending_count(), 1);
    }
}
