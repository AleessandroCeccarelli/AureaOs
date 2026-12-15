// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-APIs/aurea-desktop-api/src/text_services.rs.
use super::{
        MAX_PENDING_TEXT_INSERTIONS, MAX_TEXT_INSERTION_BYTES, TextInputAvailability,
        TextInsertionError, TextInsertionOutcome, TextInsertionRequest, TextTargetGeneration,
        text_insertion_channel,
    };

    #[test]
    fn text_insertion_request_accepts_valid_unicode_text() {
        let request = TextInsertionRequest::new("Ciao 👋").expect("valid text");
        assert_eq!(request.text(), "Ciao 👋");
        assert_eq!(request.clone().into_text(), "Ciao 👋");
    }

    #[test]
    fn text_insertion_request_rejects_empty_oversized_and_nul_text() {
        assert_eq!(
            TextInsertionRequest::new(""),
            Err(TextInsertionError::Empty)
        );
        assert_eq!(
            TextInsertionRequest::new("a".repeat(MAX_TEXT_INSERTION_BYTES + 1)),
            Err(TextInsertionError::TooLarge)
        );
        assert_eq!(
            TextInsertionRequest::new("hello\0world"),
            Err(TextInsertionError::ContainsNul)
        );
    }

    #[test]
    fn text_target_generation_matches_only_the_same_focus_and_input_instance() {
        let target = TextTargetGeneration::from_compositor(7, 11);
        assert!(target.matches(TextTargetGeneration::from_compositor(7, 11)));
        assert!(!target.matches(TextTargetGeneration::from_compositor(8, 11)));
        assert!(!target.matches(TextTargetGeneration::from_compositor(7, 12)));
    }

    #[test]
    fn text_insertion_channel_delivers_target_and_one_shot_outcome() {
        let (controller, receiver) = text_insertion_channel();
        let target = TextTargetGeneration::from_compositor(4, 9);
        let response = controller
            .submit(TextInsertionRequest::new("Ciao 👋").unwrap(), target)
            .expect("request should be admitted");

        let command = receiver.try_recv().expect("queued request");
        assert_eq!(command.request().text(), "Ciao 👋");
        assert!(command.target().matches(target));
        command.complete(TextInsertionOutcome::Accepted);

        assert_eq!(
            response
                .recv_timeout(std::time::Duration::from_secs(1))
                .unwrap(),
            TextInsertionOutcome::Accepted
        );
    }

    #[test]
    fn dropping_text_insertion_response_marks_queued_request_cancelled() {
        let (controller, receiver) = text_insertion_channel();
        let target = TextTargetGeneration::from_compositor(2, 3);
        let response = controller
            .submit(TextInsertionRequest::new("x").unwrap(), target)
            .expect("request should be admitted");
        drop(response);

        let command = receiver.try_recv().expect("queued request");
        assert!(command.is_cancelled());
    }

    #[test]
    fn text_insertion_response_timeout_marks_request_cancelled() {
        let (controller, receiver) = text_insertion_channel();
        let target = TextTargetGeneration::from_compositor(5, 8);
        let response = controller
            .submit(TextInsertionRequest::new("x").unwrap(), target)
            .expect("request should be admitted");

        assert!(matches!(
            response.recv_timeout(std::time::Duration::from_nanos(1)),
            Err(std::sync::mpsc::RecvTimeoutError::Timeout)
        ));

        let command = receiver.try_recv().expect("queued request");
        assert!(command.is_cancelled());
    }

    #[test]
    fn text_insertion_channel_rejects_overflow_without_blocking() {
        let (controller, receiver) = text_insertion_channel();
        let target = TextTargetGeneration::from_compositor(1, 1);
        let mut responses = Vec::new();

        for _ in 0..MAX_PENDING_TEXT_INSERTIONS {
            responses.push(
                controller
                    .submit(TextInsertionRequest::new("x").unwrap(), target)
                    .expect("request within capacity"),
            );
        }

        assert!(matches!(
            controller.submit(TextInsertionRequest::new("x").unwrap(), target),
            Err(TextInsertionOutcome::TransportFailure)
        ));

        drop(receiver);
        assert!(matches!(
            controller.submit(TextInsertionRequest::new("x").unwrap(), target),
            Err(TextInsertionOutcome::Unavailable)
        ));
        drop(responses);
    }

    #[test]
    fn text_input_states_and_delivery_outcomes_are_explicit() {
        assert_eq!(
            TextInputAvailability::default(),
            TextInputAvailability::Unavailable
        );
        assert_ne!(
            TextInputAvailability::Inactive,
            TextInputAvailability::Active
        );
        assert_ne!(
            TextInsertionOutcome::StaleTarget,
            TextInsertionOutcome::Accepted
        );
    }
