// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — aurea-kms
// Copyright (C) 2026 Alessandro Ceccarelli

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
