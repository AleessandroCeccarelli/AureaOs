// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Coordinates native KMS submissions with kernel page-flip completion.

use std::collections::HashMap;

use aurea_drm::DrmFramebufferId;

use crate::{
    KmsFrameError, KmsKernelEvent, KmsOutputLifecycle, KmsPageFlipCompletion,
    KmsPresentation, KmsPageFlipRouter, KmsPageFlipRouteError,
    ValidatedAtomicRequest, commit_atomic_request,
};

/// Errors returned by the native presentation coordinator.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KmsPresentationError {
    OutputAlreadyRegistered { crtc_id: u32 },
    UnknownOutput { crtc_id: u32 },
    Frame(KmsFrameError),
    PageFlip(KmsPageFlipRouteError),
    Commit(String),
}

/// One output's authoritative framebuffer lifecycle.
#[derive(Debug, Clone, PartialEq, Eq)]
struct OutputPresentation {
    lifecycle: KmsOutputLifecycle,
}

/// Coordinates accepted atomic submissions and their matching kernel events.
///
/// A framebuffer is not made current, and its predecessor is not retired,
/// until the matching page-flip event is received. The caller must keep the
/// backing allocation alive for every current, pending, or retired framebuffer
/// until the corresponding KMS detach and framebuffer-destruction operations
/// have completed.
#[derive(Debug, Default)]
pub struct KmsPresentationCoordinator {
    outputs: HashMap<u32, OutputPresentation>,
    page_flips: KmsPageFlipRouter,
}

impl KmsPresentationCoordinator {
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers an output after its initial scanout state is known.
    pub fn register_output(
        &mut self,
        crtc_id: u32,
        initial_framebuffer: Option<DrmFramebufferId>,
    ) -> Result<(), KmsPresentationError> {
        if self.outputs.contains_key(&crtc_id) {
            return Err(KmsPresentationError::OutputAlreadyRegistered { crtc_id });
        }
        self.outputs.insert(
            crtc_id,
            OutputPresentation {
                lifecycle: KmsOutputLifecycle::new(initial_framebuffer),
            },
        );
        Ok(())
    }

    /// Records a submission after the native atomic page-flip request succeeds.
    ///
    /// If event routing is inconsistent, retain the framebuffer reservation:
    /// the caller has already told us that the kernel accepted the commit.
    pub fn frame_accepted(
        &mut self,
        crtc_id: u32,
        framebuffer: DrmFramebufferId,
    ) -> Result<u64, KmsPresentationError> {
        self.reserve_frame(crtc_id, framebuffer, false)
    }

    /// Reserves lifecycle and event-routing state before issuing a native
    /// nonblocking commit. Since the kernel has not accepted the request yet,
    /// a routing failure must roll back the in-memory framebuffer reservation.
    fn reserve_frame(
        &mut self,
        crtc_id: u32,
        framebuffer: DrmFramebufferId,
        rollback_on_route_error: bool,
    ) -> Result<u64, KmsPresentationError> {
        let output = self.outputs.get_mut(&crtc_id)
            .ok_or(KmsPresentationError::UnknownOutput { crtc_id })?;
        let submission = output.lifecycle.frame_accepted(framebuffer)
            .map_err(KmsPresentationError::Frame)?;
        if let Err(error) = self.page_flips.register_submission(crtc_id, submission.sequence()) {
            if rollback_on_route_error {
                let _ = output.lifecycle.cancel_pending(submission.sequence());
            }
            return Err(KmsPresentationError::PageFlip(error));
        }
        Ok(submission.sequence())
    }

    /// Submits one already-validated native atomic request and reserves its
    /// framebuffer until the matching kernel page-flip event arrives.
    ///
    /// The coordinator reserves both lifecycle and event-routing state before
    /// issuing the nonblocking ioctl. If the kernel rejects the commit, both
    /// reservations are cancelled by exact sequence. Once the ioctl succeeds,
    /// the framebuffer remains retained until completion or confirmed scanout
    /// disable.
    pub fn submit_frame<D: drm::control::Device>(
        &mut self,
        device: &D,
        crtc_id: u32,
        framebuffer: DrmFramebufferId,
        request: ValidatedAtomicRequest,
    ) -> Result<u64, KmsPresentationError> {
        let sequence = self.reserve_frame(crtc_id, framebuffer, true)?;
        if let Err(error) = commit_atomic_request(device, request) {
            if let Some(output) = self.outputs.get_mut(&crtc_id) {
                let _ = output.lifecycle.cancel_pending(sequence);
            }
            let _ = self.page_flips.cancel_submission(crtc_id, sequence);
            return Err(KmsPresentationError::Commit(error));
        }
        Ok(sequence)
    }

    /// Completes a frame only when the kernel reports its matching page flip.
    ///
    /// VBlank and unknown events do not consume pending submissions.
    pub fn page_flip_completed(
        &mut self,
        event: KmsKernelEvent,
    ) -> Result<Option<(KmsPageFlipCompletion, KmsPresentation)>, KmsPresentationError> {
        // Validate both owners before consuming the routing entry. If output
        // state was removed or diverged during teardown/recovery, preserve the
        // event route so the mismatch remains observable and recoverable.
        if let KmsKernelEvent::PageFlip { crtc_id, .. } = &event {
            let output = self.outputs.get(crtc_id)
                .ok_or(KmsPresentationError::UnknownOutput { crtc_id: *crtc_id })?;
            let lifecycle_sequence = output.lifecycle.pending()
                .ok_or(KmsPresentationError::Frame(KmsFrameError::NoFramePending))?
                .sequence();
            let routed_sequence = self.page_flips.pending_sequence(*crtc_id)
                .ok_or(KmsPresentationError::PageFlip(
                    KmsPageFlipRouteError::NoPendingSubmission { crtc_id: *crtc_id }
                ))?;
            if lifecycle_sequence != routed_sequence {
                return Err(KmsPresentationError::Frame(KmsFrameError::UnexpectedSequence));
            }
        }

        let Some(completion) = self.page_flips.route(event)
            .map_err(KmsPresentationError::PageFlip)? else {
            return Ok(None);
        };
        let output = self.outputs.get_mut(&completion.crtc_id)
            .ok_or(KmsPresentationError::UnknownOutput { crtc_id: completion.crtc_id })?;
        let presentation = output.lifecycle.page_flip_completed(completion.submission_sequence)
            .map_err(KmsPresentationError::Frame)?;
        Ok(Some((completion, presentation)))
    }

    /// Removes an output only after the caller has successfully disabled scanout.
    ///
    /// Returned framebuffer IDs are then safe for the caller to unregister.
    pub fn disconnect_after_scanout_disabled(
        &mut self,
        crtc_id: u32,
    ) -> Result<Vec<DrmFramebufferId>, KmsPresentationError> {
        let mut output = self.outputs.remove(&crtc_id)
            .ok_or(KmsPresentationError::UnknownOutput { crtc_id })?;
        self.page_flips.cancel_crtc(crtc_id);
        Ok(output.lifecycle.disconnect_after_scanout_disabled())
    }

    pub fn pending_count(&self) -> usize {
        self.page_flips.pending_count()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn precommit_routing_failure_rolls_back_framebuffer_reservation() {
        let mut coordinator = KmsPresentationCoordinator::new();
        coordinator.register_output(4, Some(DrmFramebufferId::new(10))).unwrap();

        // Simulate stale/inconsistent event-routing state before the kernel
        // has accepted a new commit.
        coordinator.page_flips.register_submission(4, 99).unwrap();
        assert_eq!(
            coordinator.reserve_frame(4, DrmFramebufferId::new(11), true),
            Err(KmsPresentationError::PageFlip(
                KmsPageFlipRouteError::AlreadyPending { crtc_id: 4 }
            ))
        );

        let output = coordinator.outputs.get(&4).unwrap();
        assert_eq!(output.lifecycle.pending(), None);
        assert_eq!(output.lifecycle.current_framebuffer(), Some(DrmFramebufferId::new(10)));
        assert_eq!(coordinator.page_flips.pending_count(), 1);

        // Once stale routing ownership is cleared, the output can accept
        // another reservation instead of remaining permanently busy.
        coordinator.page_flips.cancel_crtc(4);
        assert_eq!(
            coordinator.frame_accepted(4, DrmFramebufferId::new(12)),
            Ok(2)
        );
    }

    #[test]
    fn matching_page_flip_advances_current_and_retires_previous_framebuffer() {
        let mut coordinator = KmsPresentationCoordinator::new();
        coordinator.register_output(4, Some(DrmFramebufferId::new(10))).unwrap();
        let sequence = coordinator.frame_accepted(4, DrmFramebufferId::new(11)).unwrap();

        let (completion, presentation) = coordinator.page_flip_completed(
            KmsKernelEvent::PageFlip {
                user_data: 0,
                crtc_id: 4,
                frame_sequence: 900,
                timestamp: Duration::from_millis(8),
            },
        ).unwrap().unwrap();

        assert_eq!(completion.submission_sequence, sequence);
        assert_eq!(presentation.current_framebuffer, DrmFramebufferId::new(11));
        assert_eq!(presentation.retired.unwrap().framebuffer(), DrmFramebufferId::new(10));
        assert_eq!(coordinator.pending_count(), 0);
    }

    #[test]
    fn vblank_does_not_complete_or_release_a_pending_frame() {
        let mut coordinator = KmsPresentationCoordinator::new();
        coordinator.register_output(4, None).unwrap();
        coordinator.frame_accepted(4, DrmFramebufferId::new(11)).unwrap();

        assert_eq!(coordinator.page_flip_completed(
            KmsKernelEvent::Vblank {
                user_data: 0,
                crtc_id: 4,
                frame_sequence: 1,
                timestamp: Duration::ZERO,
                user_data: 0,
            },
        ).unwrap(), None);
        assert_eq!(coordinator.pending_count(), 1);
    }

    #[test]
    fn disconnect_returns_current_and_pending_buffers_after_disable() {
        let mut coordinator = KmsPresentationCoordinator::new();
        coordinator.register_output(4, Some(DrmFramebufferId::new(10))).unwrap();
        coordinator.frame_accepted(4, DrmFramebufferId::new(11)).unwrap();

        let mut released = coordinator.disconnect_after_scanout_disabled(4).unwrap();
        released.sort_by_key(|framebuffer| framebuffer.raw());
        assert_eq!(released, vec![DrmFramebufferId::new(10), DrmFramebufferId::new(11)]);
        assert_eq!(coordinator.pending_count(), 0);
    }
}
