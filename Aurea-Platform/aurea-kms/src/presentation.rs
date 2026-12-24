// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Coordinates native KMS submissions with kernel page-flip completion.

use std::collections::HashMap;

use aurea_drm::DrmFramebufferId;

use crate::{
    KmsFrameError, KmsKernelEvent, KmsOutputLifecycle, KmsPageFlipCompletion,
    KmsPageFlipRouteError, KmsPresentation,
};

/// Errors returned by the native presentation coordinator.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KmsPresentationError {
    OutputAlreadyRegistered { crtc_id: u32 },
    UnknownOutput { crtc_id: u32 },
    Frame(KmsFrameError),
    PageFlip(KmsPageFlipRouteError),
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
    pending: HashMap<u32, u64>,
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
    /// If router registration fails, the lifecycle reservation is cancelled
    /// before returning, so no phantom frame remains pending.
    pub fn frame_accepted(
        &mut self,
        crtc_id: u32,
        framebuffer: DrmFramebufferId,
    ) -> Result<u64, KmsPresentationError> {
        let output = self.outputs.get_mut(&crtc_id)
            .ok_or(KmsPresentationError::UnknownOutput { crtc_id })?;
        let submission = output.lifecycle.frame_accepted(framebuffer)
            .map_err(KmsPresentationError::Frame)?;
        if self.pending.contains_key(&crtc_id) {
            // The output lifecycle is the primary guard; this branch protects
            // against inconsistent coordinator state without losing ownership.
            return Err(KmsPresentationError::PageFlip(
                KmsPageFlipRouteError::AlreadyPending { crtc_id },
            ));
        }
        self.pending.insert(crtc_id, submission.sequence());
        Ok(submission.sequence())
    }

    /// Completes a frame only when the kernel reports its matching page flip.
    ///
    /// VBlank and unknown events do not consume pending submissions.
    pub fn page_flip_completed(
        &mut self,
        event: KmsKernelEvent,
    ) -> Result<Option<(KmsPageFlipCompletion, KmsPresentation)>, KmsPresentationError> {
        let completion = match event {
            KmsKernelEvent::PageFlip { crtc_id, frame_sequence, timestamp } => {
                let sequence = self.pending.remove(&crtc_id).ok_or_else(|| {
                    KmsPresentationError::PageFlip(
                        KmsPageFlipRouteError::NoPendingSubmission { crtc_id },
                    )
                })?;
                KmsPageFlipCompletion {
                    crtc_id,
                    submission_sequence: sequence,
                    kernel_frame_sequence: frame_sequence,
                    timestamp,
                }
            }
            KmsKernelEvent::Vblank { .. } | KmsKernelEvent::Unknown { .. } => return Ok(None),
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
        self.pending.remove(&crtc_id);
        Ok(output.lifecycle.disconnect_after_scanout_disabled())
    }

    pub fn pending_count(&self) -> usize {
        self.pending.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn matching_page_flip_advances_current_and_retires_previous_framebuffer() {
        let mut coordinator = KmsPresentationCoordinator::new();
        coordinator.register_output(4, Some(DrmFramebufferId::new(10))).unwrap();
        let sequence = coordinator.frame_accepted(4, DrmFramebufferId::new(11)).unwrap();

        let (completion, presentation) = coordinator.page_flip_completed(
            KmsKernelEvent::PageFlip {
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
