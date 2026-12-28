// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — aurea-drm
// Copyright (C) 2026 Alessandro Ceccarelli

use super::{EmptyFrameAction, ModeTransitionState, StagedFrameProgress};

#[test]
fn failed_mode_change_does_not_create_rollback_target() {
    let mut state = ModeTransitionState::default();
    let result = state.stage(11, || Err("mode change rejected"));
    assert_eq!(result, Err("mode change rejected"));
    assert_eq!(state.empty_frame_action(), EmptyFrameAction::NoModeChange);
    assert!(!state.is_staged());
}

#[test]
fn staged_mode_without_frame_requires_rollback() {
    let mut state = ModeTransitionState::default();
    state.stage(11, || Ok::<_, ()>(())).unwrap();
    assert_eq!(state.empty_frame_action(), EmptyFrameAction::Rollback);
}

#[test]
fn submission_is_not_completion_and_unmatched_completion_is_ignored() {
    let mut state = ModeTransitionState::default();
    state.stage(11, || Ok::<_, ()>(())).unwrap();
    assert!(!state.frame_completed());
    assert_eq!(state.empty_frame_action(), EmptyFrameAction::Rollback);
    state.frame_queued();
    assert_eq!(
        state.staged.map(|staged| staged.frame),
        Some(StagedFrameProgress::Submitted)
    );
    assert_eq!(state.empty_frame_action(), EmptyFrameAction::KeepStaged);
}

#[test]
fn confirmed_frame_is_retained_until_batch_commit() {
    let mut state = ModeTransitionState::default();
    state.stage(11, || Ok::<_, ()>(())).unwrap();
    state.frame_queued();
    assert!(state.frame_completed());
    assert!(!state.frame_completed());
    assert_eq!(state.empty_frame_action(), EmptyFrameAction::KeepStaged);
    assert!(state.is_staged());
}

#[test]
fn failed_rollback_retains_target_and_successful_retry_clears_it() {
    let mut state = ModeTransitionState::default();
    state.stage(11, || Ok::<_, ()>(())).unwrap();
    assert_eq!(
        state.restore(|_| Err("restore rejected")),
        Err("restore rejected")
    );
    assert!(state.is_staged());
    let mut restored = None;
    assert_eq!(
        state.restore(|mode| {
            restored = Some(mode);
            Ok::<_, ()>(())
        }),
        Ok(true)
    );
    assert_eq!(restored, Some(11));
    assert!(!state.is_staged());
}

#[test]
fn commit_requires_confirmed_frame_completion() {
    let mut state = ModeTransitionState::default();
    state.stage(11, || Ok::<_, ()>(())).unwrap();
    assert!(!state.commit());
    state.frame_queued();
    assert!(!state.commit());
    assert!(state.frame_completed());
    assert!(state.commit());
    assert!(!state.is_staged());
}

#[test]
fn duplicate_queue_and_vblank_events_cannot_regress_or_double_complete() {
    let mut state = ModeTransitionState::default();
    state.stage(11, || Ok::<_, ()>(())).unwrap();
    state.frame_queued();
    state.frame_queued();
    assert_eq!(
        state.staged.map(|staged| staged.frame),
        Some(StagedFrameProgress::Submitted)
    );
    assert!(state.frame_completed());
    assert!(!state.frame_completed());
    state.frame_queued();
    assert_eq!(
        state.staged.map(|staged| staged.frame),
        Some(StagedFrameProgress::Completed)
    );
    assert!(state.commit());
    assert!(!state.commit());
}

#[test]
fn rollback_failure_keeps_original_mode_across_repeated_failures() {
    let mut state = ModeTransitionState::default();
    state.stage(11, || Ok::<_, ()>(())).unwrap();
    state.frame_queued();
    assert!(state.frame_completed());
    for _ in 0..32 {
        assert_eq!(
            state.restore(|mode| {
                assert_eq!(mode, 11);
                Err("device lost")
            }),
            Err("device lost")
        );
        assert!(state.is_staged());
        assert!(state.is_completed());
    }
    assert_eq!(
        state.restore(|mode| {
            assert_eq!(mode, 11);
            Ok::<_, ()>(())
        }),
        Ok(true)
    );
    assert!(!state.is_staged());
}

#[test]
fn delayed_and_duplicate_events_preserve_transaction_invariants() {
    for cycle in 0..10_000_u32 {
        let previous = cycle + 1;
        let mut state = ModeTransitionState::default();
        state.stage(previous, || Ok::<_, ()>(())).unwrap();
        for _ in 0..(cycle % 7) {
            state.frame_queued();
        }
        let completed = if cycle % 7 != 0 {
            assert!(state.frame_completed());
            assert!(!state.frame_completed());
            true
        } else {
            false
        };
        if cycle % 3 == 0 {
            assert_eq!(
                state.empty_frame_action(),
                if completed {
                    EmptyFrameAction::KeepStaged
                } else {
                    EmptyFrameAction::Rollback
                }
            );
            assert!(
                state
                    .restore(|mode| {
                        assert_eq!(mode, previous);
                        Ok::<_, ()>(())
                    })
                    .unwrap()
            );
        } else {
            if !completed {
                state.frame_queued();
                assert!(state.frame_completed());
            }
            for _ in 0..3 {
                assert!(!state.frame_completed());
                state.frame_queued();
                assert!(state.is_completed());
            }
            assert!(state.commit());
        }
        assert!(!state.is_staged(), "cycle {cycle} leaked staged mode state");
    }
}
