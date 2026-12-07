    use super::CaptureFrameQueue;
    use crate::{CaptureFrame, CapturePixelFormat, CaptureQueueError, CaptureTimestamp};

    fn frame(timestamp: u64, byte_len: usize) -> CaptureFrame {
        assert_eq!(byte_len % 4, 0);
        let width = (byte_len / 4) as u32;
        CaptureFrame::new(
            width,
            1,
            byte_len,
            CapturePixelFormat::Rgba8,
            CaptureTimestamp::from_nanos(timestamp),
            vec![timestamp as u8; byte_len],
        )
        .unwrap()
    }

    #[test]
    fn rejects_zero_capacity_and_zero_byte_limit() {
        assert!(matches!(CaptureFrameQueue::new(0, 16), Err(CaptureQueueError::ZeroCapacity)));
        assert!(matches!(CaptureFrameQueue::new(1, 0), Err(CaptureQueueError::ZeroByteLimit)));
    }

    #[test]
    fn accepts_frames_until_capacity_is_reached() {
        let mut queue = CaptureFrameQueue::new(2, 64).unwrap();
        assert!(queue.try_push(frame(1, 16)).is_ok());
        assert!(queue.try_push(frame(2, 16)).is_ok());
        assert_eq!(queue.len(), 2);
        assert!(queue.try_push(frame(3, 16)).is_err());
        assert_eq!(queue.dropped_frames(), 1);
    }

    #[test]
    fn enforces_byte_limit_independently_of_frame_capacity() {
        let mut queue = CaptureFrameQueue::new(8, 24).unwrap();
        assert!(queue.try_push(frame(1, 16)).is_ok());
        assert!(queue.try_push(frame(2, 16)).is_err());
        assert_eq!(queue.len(), 1);
        assert_eq!(queue.queued_bytes(), 16);
        assert_eq!(queue.dropped_frames(), 1);
    }

    #[test]
    fn rejects_duplicate_and_out_of_order_timestamps() {
        let mut queue = CaptureFrameQueue::new(8, 128).unwrap();
        assert!(queue.try_push(frame(10, 16)).is_ok());
        assert!(queue.try_push(frame(10, 16)).is_err());
        assert!(queue.try_push(frame(9, 16)).is_err());
        assert!(queue.try_push(frame(11, 16)).is_ok());
        assert_eq!(queue.dropped_frames(), 2);
    }

    #[test]
    fn popping_releases_byte_budget_but_does_not_rewind_time() {
        let mut queue = CaptureFrameQueue::new(2, 32).unwrap();
        assert!(queue.try_push(frame(100, 16)).is_ok());
        let popped = queue.pop().unwrap();
        assert_eq!(popped.timestamp().as_nanos(), 100);
        assert_eq!(queue.queued_bytes(), 0);

        assert!(queue.try_push(frame(99, 16)).is_err());
        assert!(queue.try_push(frame(101, 16)).is_ok());
    }

    #[test]
    fn queue_empty_and_accounting_remain_consistent_after_drain() {
        let mut queue = CaptureFrameQueue::new(3, 96).unwrap();
        assert!(queue.is_empty());
        for timestamp in 1..=3 {
            assert!(queue.try_push(frame(timestamp, 16)).is_ok());
        }
        assert_eq!(queue.queued_bytes(), 48);
        for _ in 0..3 {
            assert!(queue.pop().is_some());
        }
        assert!(queue.pop().is_none());
        assert!(queue.is_empty());
        assert_eq!(queue.len(), 0);
        assert_eq!(queue.queued_bytes(), 0);
    }