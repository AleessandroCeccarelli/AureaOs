// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Capture Core
// Copyright (C) 2026 Alessandro Ceccarelli

//! Session-bound, non-blocking ingress for compositor-produced CPU frames.

use std::sync::{Mutex, TryLockError};

use crate::{CaptureFrame, CaptureFrameQueue, CaptureSessionId};

/// Why a producer could not hand a frame to the capture service.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CaptureFrameSubmitError {
    WrongSession,
    Closed,
    Contended,
    Unavailable,
    QueueFull,
}

/// Errors while the worker attempts to access the frame inbox.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CaptureInboxError {
    WrongSession,
    Closed,
    Contended,
    LockPoisoned,
}

struct InboxState {
    queue: CaptureFrameQueue,
    closed: bool,
}

/// A bounded queue bound to exactly one authorized capture session.
///
/// Producers use `try_submit`: they never wait for the worker or encoder.
/// Lock contention and capacity exhaustion reject the new frame instead of
/// delaying the compositor's presentation path.
pub struct CaptureFrameInbox {
    session_id: CaptureSessionId,
    state: Mutex<InboxState>,
}

impl CaptureFrameInbox {
    pub fn new(session_id: CaptureSessionId, queue: CaptureFrameQueue) -> Self {
        Self {
            session_id,
            state: Mutex::new(InboxState {
                queue,
                closed: false,
            }),
        }
    }

    pub const fn session_id(&self) -> CaptureSessionId {
        self.session_id
    }

    /// Attempts to enqueue one frame without waiting for the worker lock.
    pub fn try_submit(
        &self,
        session_id: CaptureSessionId,
        frame: CaptureFrame,
    ) -> Result<(), CaptureFrameSubmitError> {
        if session_id != self.session_id {
            return Err(CaptureFrameSubmitError::WrongSession);
        }

        match self.state.try_lock() {
            Ok(state) if state.closed => Err(CaptureFrameSubmitError::Closed),
            Ok(mut state) => state
                .queue
                .try_push(frame)
                .map_err(|_| CaptureFrameSubmitError::QueueFull),
            Err(TryLockError::WouldBlock) => Err(CaptureFrameSubmitError::Contended),
            Err(TryLockError::Poisoned(_)) => Err(CaptureFrameSubmitError::Unavailable),
        }
    }

    /// Prevents any future frame submission for this session.
    pub fn close(&self) -> Result<(), CaptureInboxError> {
        match self.state.try_lock() {
            Ok(mut state) => {
                state.closed = true;
                Ok(())
            }
            Err(TryLockError::WouldBlock) => Err(CaptureInboxError::Contended),
            Err(TryLockError::Poisoned(_)) => Err(CaptureInboxError::LockPoisoned),
        }
    }

    pub fn is_closed(&self) -> Result<bool, CaptureInboxError> {
        match self.state.try_lock() {
            Ok(state) => Ok(state.closed),
            Err(TryLockError::WouldBlock) => Err(CaptureInboxError::Contended),
            Err(TryLockError::Poisoned(_)) => Err(CaptureInboxError::LockPoisoned),
        }
    }

    pub(crate) fn try_with_state<R>(
        &self,
        session_id: CaptureSessionId,
        operation: impl FnOnce(&mut CaptureFrameQueue, &mut bool) -> R,
    ) -> Result<R, CaptureInboxError> {
        if session_id != self.session_id {
            return Err(CaptureInboxError::WrongSession);
        }

        match self.state.try_lock() {
            Ok(state) if state.closed => Err(CaptureInboxError::Closed),
            Ok(mut state) => {
                let InboxState { queue, closed } = &mut *state;
                Ok(operation(queue, closed))
            }
            Err(TryLockError::WouldBlock) => Err(CaptureInboxError::Contended),
            Err(TryLockError::Poisoned(_)) => Err(CaptureInboxError::LockPoisoned),
        }
    }
}


#[cfg(test)]
mod tests {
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
}
