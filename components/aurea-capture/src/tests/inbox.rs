    use super::{CaptureFrameInbox, CaptureFrameSubmitError, CaptureInboxError};
    use crate::{
        CaptureFrame, CaptureFrameQueue, CapturePixelFormat, CaptureSessionId, CaptureTimestamp,
    };
    use std::panic::{AssertUnwindSafe, catch_unwind};

    fn frame(timestamp: u64) -> CaptureFrame {
        CaptureFrame::new(
            1,
            1,
            4,
            CapturePixelFormat::Rgba8,
            CaptureTimestamp::from_nanos(timestamp),
            vec![0; 4],
        )
        .unwrap()
    }

    fn inbox(capacity: usize) -> CaptureFrameInbox {
        CaptureFrameInbox::new(
            CaptureSessionId::from_value(41),
            CaptureFrameQueue::new(capacity, capacity * 4).unwrap(),
        )
    }

    #[test]
    fn accepts_frames_only_for_the_bound_session() {
        let inbox = inbox(2);
        assert_eq!(inbox.session_id().value(), 41);
        assert_eq!(
            inbox.try_submit(CaptureSessionId::from_value(42), frame(1)),
            Err(CaptureFrameSubmitError::WrongSession)
        );
        assert!(inbox.try_submit(CaptureSessionId::from_value(41), frame(1)).is_ok());
    }

    #[test]
    fn rejects_submissions_after_close() {
        let inbox = inbox(2);
        inbox.close().unwrap();
        assert!(inbox.is_closed().unwrap());
        assert_eq!(
            inbox.try_submit(CaptureSessionId::from_value(41), frame(1)),
            Err(CaptureFrameSubmitError::Closed)
        );
    }

    #[test]
    fn close_is_idempotent() {
        let inbox = inbox(1);
        inbox.close().unwrap();
        inbox.close().unwrap();
        assert!(inbox.is_closed().unwrap());
    }

    #[test]
    fn maps_queue_capacity_exhaustion_to_queue_full() {
        let inbox = inbox(1);
        assert!(inbox.try_submit(CaptureSessionId::from_value(41), frame(1)).is_ok());
        assert_eq!(
            inbox.try_submit(CaptureSessionId::from_value(41), frame(2)),
            Err(CaptureFrameSubmitError::QueueFull)
        );
    }

    #[test]
    fn reports_lock_contention_without_blocking_producer() {
        let inbox = inbox(1);
        let _guard = inbox.state.lock().unwrap();
        assert_eq!(
            inbox.try_submit(CaptureSessionId::from_value(41), frame(1)),
            Err(CaptureFrameSubmitError::Contended)
        );
        assert_eq!(inbox.is_closed(), Err(CaptureInboxError::Contended));
    }

    #[test]
    fn reports_poisoned_lock_as_unavailable() {
        let inbox = inbox(1);
        let _ = catch_unwind(AssertUnwindSafe(|| {
            let _guard = inbox.state.lock().unwrap();
            panic!("poison test lock");
        }));
        assert_eq!(
            inbox.try_submit(CaptureSessionId::from_value(41), frame(1)),
            Err(CaptureFrameSubmitError::Unavailable)
        );
        assert_eq!(inbox.is_closed(), Err(CaptureInboxError::LockPoisoned));
    }

    #[test]
    fn worker_access_checks_session_and_closed_state() {
        let inbox = inbox(1);
        assert_eq!(
            inbox.try_with_state(CaptureSessionId::from_value(99), |_, _| ()),
            Err(CaptureInboxError::WrongSession)
        );
        inbox.close().unwrap();
        assert_eq!(
            inbox.try_with_state(CaptureSessionId::from_value(41), |_, _| ()),
            Err(CaptureInboxError::Closed)
        );
    }

    #[test]
    fn worker_can_mutate_queue_and_close_state_atomically() {
        let inbox = inbox(2);
        let result = inbox.try_with_state(CaptureSessionId::from_value(41), |queue, closed| {
            queue.try_push(frame(1)).is_ok() && {
                *closed = true;
                true
            }
        });
        assert_eq!(result, Ok(true));
        assert!(inbox.is_closed().unwrap());
        assert_eq!(
            inbox.try_submit(CaptureSessionId::from_value(41), frame(2)),
            Err(CaptureFrameSubmitError::Closed)
        );
    }