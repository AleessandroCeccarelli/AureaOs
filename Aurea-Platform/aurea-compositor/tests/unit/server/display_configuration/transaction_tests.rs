// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-Platform/aurea-compositor/src/server/display_configuration/transaction.rs.
use super::*;

    fn candidate() -> OutputManager {
        OutputManager::new()
    }

    #[test]
    fn waits_for_every_distinct_output_vblank() {
        let mut transaction =
            PendingDisplayConfiguration::new(candidate(), vec![11, 12], vec![11, 12]).unwrap();

        assert!(!transaction.is_ready());
        assert!(transaction.on_vblank(11));
        assert!(!transaction.is_ready());
        assert!(!transaction.on_vblank(99));
        assert!(transaction.on_vblank(12));
        assert!(transaction.is_ready());
    }

    #[test]
    fn multi_output_completion_can_arrive_in_reverse_order() {
        let mut transaction =
            PendingDisplayConfiguration::new(candidate(), vec![11, 12], vec![11, 12]).unwrap();

        assert!(transaction.on_vblank(12));
        assert!(!transaction.is_ready());
        assert!(transaction.on_vblank(11));
        assert!(transaction.is_ready());
    }

    #[test]
    fn invalidation_prevents_commit_even_after_all_vblanks() {
        let mut transaction =
            PendingDisplayConfiguration::new(candidate(), vec![11], vec![11]).unwrap();

        assert!(transaction.on_vblank(11));
        transaction.invalidate();

        assert!(!transaction.is_ready());
        assert!(transaction.is_invalidated());
        assert!(transaction.into_candidate().is_err());
    }

    #[test]
    fn rejects_empty_or_duplicate_participants() {
        assert!(PendingDisplayConfiguration::new(candidate(), vec![], vec![]).is_err());
        assert!(PendingDisplayConfiguration::new(candidate(), vec![11, 11], vec![11]).is_err());
    }

    #[test]
    fn candidate_can_only_be_taken_after_all_vblanks() {
        let mut transaction =
            PendingDisplayConfiguration::new(candidate(), vec![11], vec![11]).unwrap();

        transaction = match transaction.into_candidate() {
            Err(transaction) => transaction,
            Ok(_) => panic!("transaction committed before its VBlank"),
        };
        assert!(transaction.on_vblank(11));
        assert!(transaction.into_candidate().is_ok());
    }
    #[test]
    fn unrelated_output_removal_does_not_invalidate_the_pending_transaction() {
        let mut transaction =
            PendingDisplayConfiguration::new(candidate(), vec![11, 12], vec![11, 12]).unwrap();

        transaction.invalidate_output(99);

        assert!(!transaction.is_invalidated());
        assert!(!transaction.is_ready());
        assert!(transaction.on_vblank(11));
        assert!(transaction.on_vblank(12));
        assert!(transaction.is_ready());
    }

    #[test]
    fn duplicate_vblank_and_unknown_output_events_are_idempotent() {
        let mut transaction =
            PendingDisplayConfiguration::new(candidate(), vec![11, 12], vec![11, 12]).unwrap();

        assert!(!transaction.on_vblank(99));
        assert!(transaction.on_vblank(11));
        assert!(!transaction.on_vblank(11));
        assert!(!transaction.is_ready());
        assert!(transaction.on_vblank(12));
        assert!(transaction.is_ready());
        assert!(!transaction.on_vblank(12));
        assert!(transaction.is_ready());
    }

    #[test]
    fn completion_is_reported_once_after_all_outputs_finish() {
        let (sender, receiver) = std::sync::mpsc::channel();
        let mut transaction =
            PendingDisplayConfiguration::new(candidate(), vec![11, 12], vec![11, 12])
                .unwrap()
                .with_completion(sender);

        assert!(transaction.on_vblank(12));
        assert!(receiver.try_recv().is_err());
        assert!(transaction.on_vblank(11));
        let (_, _, completion) = transaction.into_candidate().unwrap();
        completion.send(Ok(())).unwrap();

        assert_eq!(receiver.try_recv(), Ok(Ok(())));
        assert!(receiver.try_recv().is_err());
    }
