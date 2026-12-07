// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Capture Core
// Copyright (C) 2026 Alessandro Ceccarelli

//! Bounded, non-blocking frame queue for capture-to-encoder handoff.

use std::collections::VecDeque;

use crate::{CaptureFrame, CaptureQueueError};

/// A bounded queue that never blocks the compositor or capture producer.
///
/// When full, a newly submitted frame is rejected. The producer can count the
/// drop and continue rendering without waiting for a media encoder.
#[derive(Debug)]
pub struct CaptureFrameQueue {
    capacity: usize,
    queued_bytes: usize,
    byte_limit: usize,
    frames: VecDeque<CaptureFrame>,
    dropped_frames: u64,
    last_timestamp: Option<crate::CaptureTimestamp>,
}

impl CaptureFrameQueue {
    /// Creates a queue with a fixed non-zero frame capacity.
    pub fn new(capacity: usize, byte_limit: usize) -> Result<Self, CaptureQueueError> {
        if capacity == 0 {
            return Err(CaptureQueueError::ZeroCapacity);
        }

        if byte_limit == 0 {
            return Err(CaptureQueueError::ZeroByteLimit);
        }

        Ok(Self {
            capacity,
            queued_bytes: 0,
            byte_limit,
            frames: VecDeque::with_capacity(capacity),
            dropped_frames: 0,
            last_timestamp: None,
        })
    }

    /// Enqueues a frame without waiting for the consumer.
    ///
    /// Returns the rejected frame when the queue is full.
    pub fn try_push(&mut self, frame: CaptureFrame) -> Result<(), CaptureFrame> {
        let Some(next_queued_bytes) = self.queued_bytes.checked_add(frame.byte_len()) else {
            self.dropped_frames = self.dropped_frames.saturating_add(1);
            return Err(frame);
        };

        if self.frames.len() >= self.capacity
            || next_queued_bytes > self.byte_limit
            || self
                .last_timestamp
                .is_some_and(|timestamp| frame.timestamp() <= timestamp)
        {
            self.dropped_frames = self.dropped_frames.saturating_add(1);
            return Err(frame);
        }

        self.queued_bytes = next_queued_bytes;
        self.last_timestamp = Some(frame.timestamp());
        self.frames.push_back(frame);
        Ok(())
    }

    /// Removes the oldest frame for the encoder or image writer.
    pub fn pop(&mut self) -> Option<CaptureFrame> {
        let frame = self.frames.pop_front()?;
        self.queued_bytes = self.queued_bytes.saturating_sub(frame.byte_len());
        Some(frame)
    }

    pub fn len(&self) -> usize {
        self.frames.len()
    }

    pub fn is_empty(&self) -> bool {
        self.frames.is_empty()
    }

    pub const fn capacity(&self) -> usize {
        self.capacity
    }

    pub const fn queued_bytes(&self) -> usize {
        self.queued_bytes
    }

    pub const fn byte_limit(&self) -> usize {
        self.byte_limit
    }

    pub const fn dropped_frames(&self) -> u64 {
        self.dropped_frames
    }
}


#[cfg(test)]
mod tests {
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
}
