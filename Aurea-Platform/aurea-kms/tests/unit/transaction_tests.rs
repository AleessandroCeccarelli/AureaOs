// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — aurea-kms
// Copyright (C) 2026 Alessandro Ceccarelli

use super::*;

fn mode(width: u32) -> DrmDisplayMode {
    DrmDisplayMode::new(width, 1080, 60_000, 148_500, 2200, 1125, 0).unwrap()
}

fn transaction() -> KmsModeTransaction {
    KmsModeTransaction::prepare(
        DrmConnectorId::new(1),
        DrmCrtcId::new(2),
        mode(1920),
        mode(2560),
        Some(DrmFramebufferId::new(3)),
    )
    .unwrap()
}

#[test]
fn mode_is_confirmed_only_after_first_page_flip() {
    let mut tx = transaction();
    tx.applied().unwrap();
    assert_eq!(tx.phase(), KmsModePhase::Applied);
    tx.first_frame_queued().unwrap();
    assert_eq!(tx.phase(), KmsModePhase::FirstFrameQueued);
    tx.page_flip_completed().unwrap();
    assert!(tx.is_confirmed());
}

#[test]
fn failed_first_frame_requires_explicit_rollback() {
    let mut tx = transaction();
    tx.applied().unwrap();
    assert!(tx.require_rollback());
    assert_eq!(tx.phase(), KmsModePhase::RollbackRequired);
    tx.rollback_completed().unwrap();
    assert!(tx.is_rolled_back());
    assert!(!tx.is_confirmed());
    assert!(!tx.require_rollback());
}

#[test]
fn duplicate_or_out_of_order_events_are_rejected() {
    let mut tx = transaction();
    assert_eq!(tx.first_frame_queued(), Err(KmsTransactionError::NotStaged));
    tx.applied().unwrap();
    tx.first_frame_queued().unwrap();
    tx.page_flip_completed().unwrap();
    assert_eq!(
        tx.page_flip_completed(),
        Err(KmsTransactionError::FrameNotQueued)
    );
    assert!(!tx.require_rollback());
}

#[test]
fn no_op_mode_change_is_rejected() {
    assert_eq!(
        KmsModeTransaction::prepare(
            DrmConnectorId::new(1),
            DrmCrtcId::new(2),
            mode(1920),
            mode(1920),
            None
        ),
        Err(KmsTransactionError::CannotCommit)
    );
}
