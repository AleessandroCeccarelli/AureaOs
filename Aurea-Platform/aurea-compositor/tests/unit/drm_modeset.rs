use super::{EmptyFrameAction, StagedFrameProgress, StagedModeState};

    #[test]
    fn failed_mode_change_does_not_create_a_rollback_target() {
        let mut state = StagedModeState::default();
        let result = state.stage(11, || Err("mode change rejected"));

        assert_eq!(result, Err("mode change rejected"));
        assert_eq!(state.empty_frame_action(), EmptyFrameAction::NoModeChange);
        assert!(!state.is_staged());
    }

    #[test]
    fn staged_mode_with_no_submitted_frame_requires_rollback_on_empty_frame() {
        let mut state = StagedModeState::default();
        state.stage(11, || Ok::<_, ()>(())).unwrap();

        assert_eq!(
            state.empty_frame_action(),
            EmptyFrameAction::Rollback,
            "no frame has been submitted to realize the staged mode"
        );
    }

    #[test]
    fn submission_is_not_completion_and_unmatched_completion_is_ignored() {
        let mut state = StagedModeState::default();
        state.stage(11, || Ok::<_, ()>(())).unwrap();

        assert!(!state.frame_completed(), "there is no submitted frame");
        assert_eq!(
            state.empty_frame_action(),
            EmptyFrameAction::Rollback,
            "an unmatched completion must not advance the mode transaction"
        );

        state.frame_queued();
        assert_eq!(
            state.staged.map(|staged| staged.frame),
            Some(StagedFrameProgress::Submitted)
        );
        assert_eq!(
            state.empty_frame_action(),
            EmptyFrameAction::KeepStaged,
            "a submitted frame is still owned by KMS until its VBlank"
        );
    }

    #[test]
    fn confirmed_first_frame_makes_later_empty_frames_nonfatal() {
        let mut state = StagedModeState::default();
        state.stage(11, || Ok::<_, ()>(())).unwrap();
        state.frame_queued();

        assert!(state.frame_completed());
        assert!(!state.frame_completed(), "completion is recorded once");
        assert_eq!(
            state.staged.map(|staged| staged.frame),
            Some(StagedFrameProgress::Completed)
        );
        assert_eq!(state.empty_frame_action(), EmptyFrameAction::KeepStaged);
        assert!(
            state.is_staged(),
            "batch rollback remains possible until commit"
        );
    }

    #[test]
    fn failed_rollback_retains_target_and_successful_retry_clears_it() {
        let mut state = StagedModeState::default();
        state.stage(11, || Ok::<_, ()>(())).unwrap();

        assert_eq!(
            state.restore(|_| Err("restore rejected")),
            Err("restore rejected")
        );
        assert!(
            state.is_staged(),
            "failed restoration must remain retryable"
        );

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
        assert_eq!(state.restore(|_| Ok::<_, ()>(())), Ok(false));
    }

    #[test]
    fn multi_output_keeps_completed_member_staged_until_batch_commit_or_abort() {
        let mut first_output = StagedModeState::default();
        let mut second_output = StagedModeState::default();
        first_output.stage(11, || Ok::<_, ()>(())).unwrap();
        second_output.stage(22, || Ok::<_, ()>(())).unwrap();

        first_output.frame_queued();
        assert!(first_output.frame_completed());
        assert_eq!(
            first_output.empty_frame_action(),
            EmptyFrameAction::KeepStaged
        );
        assert_eq!(
            second_output.empty_frame_action(),
            EmptyFrameAction::Rollback
        );

        // A failure on the second output still requires restoring both CRTCs;
        // first_output's confirmed page flip did not discard its rollback mode.
        let mut restored = Vec::new();
        assert_eq!(
            first_output.restore(|mode| {
                restored.push(mode);
                Ok::<_, ()>(())
            }),
            Ok(true)
        );
        assert_eq!(
            second_output.restore(|mode| {
                restored.push(mode);
                Ok::<_, ()>(())
            }),
            Ok(true)
        );
        assert_eq!(restored, [11, 22]);
        assert!(!first_output.is_staged());
        assert!(!second_output.is_staged());
    }

    #[test]
    fn commit_requires_confirmed_frame_completion() {
        let mut state = StagedModeState::default();
        state.stage(11, || Ok::<_, ()>(())).unwrap();

        assert!(!state.commit());
        assert!(state.is_staged());

        state.frame_queued();
        assert!(!state.commit());
        assert!(state.is_staged());

        assert!(state.frame_completed());
        assert!(state.commit());
        assert!(!state.is_staged());
    }

    #[test]
    fn duplicate_queue_and_vblank_events_cannot_regress_or_double_complete() {
        let mut state = StagedModeState::default();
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
        let mut state = StagedModeState::default();
        state.stage(11, || Ok::<_, ()>(())).unwrap();
        state.frame_queued();
        assert!(state.frame_completed());

        for _ in 0..32 {
            assert_eq!(
                state.restore(|mode| {
                    assert_eq!(mode, 11);
                    Err("simulated device loss")
                }),
                Err("simulated device loss")
            );
            assert!(state.is_staged(), "failed rollback must retain ownership");
            assert!(
                state.is_completed(),
                "rollback failure must not corrupt frame state"
            );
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
    fn long_sequence_of_duplicate_and_delayed_kms_events_preserves_invariants() {
        // Deterministic stress of transaction state; no physical DRM device is touched.
        for cycle in 0..10_000_u32 {
            let previous_mode = cycle + 1;
            let mut state = StagedModeState::default();
            state.stage(previous_mode, || Ok::<_, ()>(())).unwrap();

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
                            assert_eq!(mode, previous_mode);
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
