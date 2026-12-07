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

/// A bounded queue bound to exactly one authorized capture session.
///
/// Producers use `try_submit`: they never wait for the worker or encoder.
/// Lock contention and capacity exhaustion reject the new frame instead of
/// delaying the compositor's presentation path.
pub struct CaptureFrameInbox {
    session_id: CaptureSessionId,
    queue: Mutex<CaptureFrameQueue>,
    closed: Mutex<bool>,
}

impl CaptureFrameInbox {
    pub fn new(
        session_id: CaptureSessionId,
        queue: CaptureFrameQueue,
    ) -> Self {
        Self {
            session_id,
            queue: Mutex::new(queue),
            closed: Mutex::new(false),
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

        match self.closed.try_lock() {
            Ok(closed) if *closed => return Err(CaptureFrameSubmitError::Closed),
            Ok(_) => {}
            Err(TryLockError::WouldBlock) => return Err(CaptureFrameSubmitError::Contended),
            Err(TryLockError::Poisoned(_)) => return Err(CaptureFrameSubmitError::Contended),
        }

        match self.queue.try_lock() {
            Ok(mut queue) => queue
                .try_push(frame)
                .map_err(|_| CaptureFrameSubmitError::QueueFull),
            Err(TryLockError::WouldBlock) => Err(CaptureFrameSubmitError::Contended),
            Err(TryLockError::Poisoned(_)) => Err(CaptureFrameSubmitError::Contended),
        }
    }

    /// Prevents any future frame submission for this session.
    pub fn close(&self) -> Result<(), CaptureInboxError> {
        match self.closed.try_lock() {
            Ok(mut closed) => {
                *closed = true;
                Ok(())
            }
            Err(TryLockError::WouldBlock) => Err(CaptureInboxError::Contended),
            Err(TryLockError::Poisoned(_)) => Err(CaptureInboxError::LockPoisoned),
        }
    }

    pub fn is_closed(&self) -> Result<bool, CaptureInboxError> {
        match self.closed.try_lock() {
            Ok(closed) => Ok(*closed),
            Err(TryLockError::WouldBlock) => Err(CaptureInboxError::Contended),
            Err(TryLockError::Poisoned(_)) => Err(CaptureInboxError::LockPoisoned),
        }
    }

    pub(crate) fn try_with_queue<R>(
        &self,
        session_id: CaptureSessionId,
        operation: impl FnOnce(&mut CaptureFrameQueue) -> R,
    ) -> Result<R, CaptureInboxError> {
        if session_id != self.session_id {
            return Err(CaptureInboxError::WrongSession);
        }

        match self.closed.try_lock() {
            Ok(closed) if *closed => return Err(CaptureInboxError::Closed),
            Ok(_) => {}
            Err(TryLockError::WouldBlock) => return Err(CaptureInboxError::Contended),
            Err(TryLockError::Poisoned(_)) => return Err(CaptureInboxError::LockPoisoned),
        }

        match self.queue.try_lock() {
            Ok(mut queue) => Ok(operation(&mut queue)),
            Err(TryLockError::WouldBlock) => Err(CaptureInboxError::Contended),
            Err(TryLockError::Poisoned(_)) => Err(CaptureInboxError::LockPoisoned),
        }
    }
}
