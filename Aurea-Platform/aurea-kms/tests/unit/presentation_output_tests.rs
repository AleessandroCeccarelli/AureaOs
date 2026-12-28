// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — aurea-kms
// Copyright (C) 2026 Alessandro Ceccarelli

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
