// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Per-output page-flip and scanout-buffer lifetime state.

use aurea_drm::DrmFramebufferId;

/// A submitted frame waiting for its matching page-flip completion.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KmsFrameSubmission {
    sequence: u64,
    framebuffer: DrmFramebufferId,
}

impl KmsFrameSubmission {
    pub const fn sequence(self) -> u64 {
        self.sequence
    }
    pub const fn framebuffer(self) -> DrmFramebufferId {
        self.framebuffer
    }
}

/// Buffer retired only after the replacement frame reached scanout.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KmsRetiredBuffer {
    framebuffer: DrmFramebufferId,
    completed_sequence: u64,
}

impl KmsRetiredBuffer {
    pub const fn framebuffer(self) -> DrmFramebufferId {
        self.framebuffer
    }
    pub const fn completed_sequence(self) -> u64 {
        self.completed_sequence
    }
}

/// Result of a completed page flip.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KmsPresentation {
    pub sequence: u64,
    pub current_framebuffer: DrmFramebufferId,
    pub retired: Option<KmsRetiredBuffer>,
}

/// Errors from the output presentation lifecycle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KmsFrameError {
    FrameAlreadyPending,
    NoFramePending,
    UnexpectedSequence,
    SequenceExhausted,
}

/// Reserves one frame on every supplied output lifecycle as one
/// owner-thread operation. All entries are validated before the first
/// lifecycle changes, so a rejected batch leaves every output untouched.
pub fn frame_accepted_batch(
    entries: &mut [(&mut KmsOutputLifecycle, DrmFramebufferId)],
) -> Result<Vec<KmsFrameSubmission>, KmsFrameError> {
    for (lifecycle, _) in entries.iter() {
        lifecycle.validate_frame_acceptance()?;
    }

    let mut submissions = Vec::with_capacity(entries.len());
    for (lifecycle, framebuffer) in entries.iter_mut() {
        // The preflight above proves this cannot fail while exclusive
        // mutable access to the full batch is retained.
        let submission = lifecycle
            .frame_accepted(*framebuffer)
            .expect("preflighted output lifecycle reservation must succeed");
        submissions.push(submission);
    }
    Ok(submissions)
}

/// Owns the logical frame-in-flight state for one physical output.
///
/// The Linux KMS adapter owns ioctl/event-source mechanics. This service owns
/// ordering and guarantees that the previous scanout buffer is retired only
/// after the matching completion event.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KmsOutputLifecycle {
    current: Option<DrmFramebufferId>,
    pending: Option<KmsFrameSubmission>,
    next_sequence: u64,
    disconnected: bool,
}

impl Default for KmsOutputLifecycle {
    fn default() -> Self {
        Self {
            current: None,
            pending: None,
            next_sequence: 1,
            disconnected: false,
        }
    }
}

impl KmsOutputLifecycle {
    pub fn new(initial_framebuffer: Option<DrmFramebufferId>) -> Self {
        Self {
            current: initial_framebuffer,
            ..Self::default()
        }
    }

    pub const fn current_framebuffer(&self) -> Option<DrmFramebufferId> {
        self.current
    }
    pub const fn pending(&self) -> Option<KmsFrameSubmission> {
        self.pending
    }
    pub const fn is_disconnected(&self) -> bool {
        self.disconnected
    }

    /// Preflights a complete set of output frame reservations before any
    /// lifecycle is mutated. The caller must retain exclusive mutable access
    /// to every lifecycle through the subsequent batch acceptance.
    pub fn validate_frame_acceptance(&self) -> Result<(), KmsFrameError> {
        if self.disconnected {
            return Err(KmsFrameError::NoFramePending);
        }
        if self.pending.is_some() {
            return Err(KmsFrameError::FrameAlreadyPending);
        }
        self.next_sequence
            .checked_add(1)
            .ok_or(KmsFrameError::SequenceExhausted)?;
        Ok(())
    }

    /// Records a frame only after the platform has accepted its page-flip request.
    pub fn frame_accepted(
        &mut self,
        framebuffer: DrmFramebufferId,
    ) -> Result<KmsFrameSubmission, KmsFrameError> {
        self.validate_frame_acceptance()?;
        let sequence = self.next_sequence;
        self.next_sequence += 1;
        let submission = KmsFrameSubmission {
            sequence,
            framebuffer,
        };
        self.pending = Some(submission);
        Ok(submission)
    }

    /// Cancels only the exact pending reservation that has not been presented.
    ///
    /// This is intended for rolling back an in-memory coordinator reservation
    /// when a second, coupled owner rejects registration. It must not be used
    /// to cancel a kernel-accepted commit; that path requires confirmed
    /// completion or scanout disable.
    pub fn cancel_pending(&mut self, sequence: u64) -> Result<DrmFramebufferId, KmsFrameError> {
        let pending = self.pending.ok_or(KmsFrameError::NoFramePending)?;
        if pending.sequence != sequence {
            return Err(KmsFrameError::UnexpectedSequence);
        }
        self.pending = None;
        Ok(pending.framebuffer)
    }

    /// Consumes only the completion matching the in-flight submission.
    pub fn page_flip_completed(&mut self, sequence: u64) -> Result<KmsPresentation, KmsFrameError> {
        let pending = self.pending.ok_or(KmsFrameError::NoFramePending)?;
        if pending.sequence != sequence {
            return Err(KmsFrameError::UnexpectedSequence);
        }
        self.pending = None;
        let previous = self.current.replace(pending.framebuffer);
        Ok(KmsPresentation {
            sequence,
            current_framebuffer: pending.framebuffer,
            retired: previous.map(|framebuffer| KmsRetiredBuffer {
                framebuffer,
                completed_sequence: sequence,
            }),
        })
    }

    /// Marks a removed output unavailable and returns every buffer whose
    /// ownership can be released after the platform has disabled scanout.
    pub fn disconnect_after_scanout_disabled(&mut self) -> Vec<DrmFramebufferId> {
        self.disconnected = true;
        let mut buffers = Vec::with_capacity(2);
        if let Some(pending) = self.pending.take() {
            buffers.push(pending.framebuffer);
        }
        if let Some(current) = self.current.take()
            && !buffers.contains(&current)
        {
            buffers.push(current);
        }
        buffers
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_matching_page_flip_retires_previous_scanout() {
        let mut output = KmsOutputLifecycle::new(Some(DrmFramebufferId::new(10)));
        let submitted = output.frame_accepted(DrmFramebufferId::new(11)).unwrap();
        assert_eq!(
            output.page_flip_completed(submitted.sequence() + 1),
            Err(KmsFrameError::UnexpectedSequence)
        );
        assert_eq!(
            output.current_framebuffer(),
            Some(DrmFramebufferId::new(10))
        );
        let done = output.page_flip_completed(submitted.sequence()).unwrap();
        assert_eq!(done.current_framebuffer, DrmFramebufferId::new(11));
        assert_eq!(
            done.retired.unwrap().framebuffer(),
            DrmFramebufferId::new(10)
        );
    }

    #[test]
    fn one_frame_may_be_in_flight_per_output() {
        let mut output = KmsOutputLifecycle::default();
        output.frame_accepted(DrmFramebufferId::new(1)).unwrap();
        assert_eq!(
            output.frame_accepted(DrmFramebufferId::new(2)),
            Err(KmsFrameError::FrameAlreadyPending)
        );
    }

    #[test]
    fn disconnect_returns_pending_and_current_buffers_after_disable() {
        let mut output = KmsOutputLifecycle::new(Some(DrmFramebufferId::new(4)));
        output.frame_accepted(DrmFramebufferId::new(5)).unwrap();
        let mut released = output.disconnect_after_scanout_disabled();
        released.sort_by_key(|buffer| buffer.raw());
        assert_eq!(
            released,
            vec![DrmFramebufferId::new(4), DrmFramebufferId::new(5)]
        );
        assert!(output.is_disconnected());
        assert_eq!(
            output.frame_accepted(DrmFramebufferId::new(6)),
            Err(KmsFrameError::NoFramePending)
        );
    }

    #[test]
    fn first_frame_has_no_previous_buffer_to_retire() {
        let mut output = KmsOutputLifecycle::default();
        let submitted = output.frame_accepted(DrmFramebufferId::new(7)).unwrap();
        let done = output.page_flip_completed(submitted.sequence()).unwrap();
        assert_eq!(done.retired, None);
    }
}
