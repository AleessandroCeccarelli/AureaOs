// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Capture Core
// Copyright (C) 2026 Alessandro Ceccarelli

//! Bounded frame handoff from capture queues to an output pipeline.

use crate::{
    CaptureFrame, CaptureFrameInbox, CaptureFrameQueue, CaptureInboxError, CaptureSessionId,
};

/// Result category returned by an injected authorization or output adapter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CaptureWorkerAdapterError {
    AccessDenied,
    Unavailable,
    Failed,
}

/// Revalidates a session before a batch of frames is accepted by an output.
pub trait CaptureBatchAuthorizer: Send + Sync {
    fn authorize_batch(&self, session_id: CaptureSessionId)
        -> Result<(), CaptureWorkerAdapterError>;
}

/// Receives owned frames in timestamp order.
pub trait CaptureFrameSink: Send {
    fn write_frame(
        &mut self,
        session_id: CaptureSessionId,
        frame: CaptureFrame,
    ) -> Result<(), CaptureWorkerAdapterError>;
}

/// Explicit lifecycle of the bounded frame worker pump.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CaptureWorkerState {
    Idle,
    Running,
    Stopped,
    AuthorizationLost,
    Failed,
}

/// Outcome of one bounded processing pass.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CaptureBatchReport {
    pub delivered_frames: usize,
    pub remaining_frames: usize,
}

/// Errors returned by the worker pump.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CaptureWorkerError {
    ZeroBatchLimit,
    NotRunning,
    AuthorizationDenied,
    AuthorizationUnavailable,
    AuthorizationFailed,
    SinkUnavailable,
    SinkFailed,
    InboxWrongSession,
    InboxClosed,
    InboxContended,
    InboxUnavailable,
    InboxNotDrained,
}

/// A caller-driven worker pump. Each call processes no more than its configured
/// batch limit; scheduling it on a dedicated worker thread/task is the service's
/// responsibility. It never waits for a frame to arrive.
pub struct CaptureFrameWorker {
    session_id: CaptureSessionId,
    authorizer: Box<dyn CaptureBatchAuthorizer>,
    sink: Box<dyn CaptureFrameSink>,
    state: CaptureWorkerState,
    batch_limit: usize,
    delivered_frames: u64,
}

impl CaptureFrameWorker {
    pub fn new(
        session_id: CaptureSessionId,
        authorizer: Box<dyn CaptureBatchAuthorizer>,
        sink: Box<dyn CaptureFrameSink>,
        batch_limit: usize,
    ) -> Result<Self, CaptureWorkerError> {
        if batch_limit == 0 {
            return Err(CaptureWorkerError::ZeroBatchLimit);
        }

        Ok(Self {
            session_id,
            authorizer,
            sink,
            state: CaptureWorkerState::Idle,
            batch_limit,
            delivered_frames: 0,
        })
    }

    pub fn start(&mut self) -> Result<(), CaptureWorkerError> {
        if self.state != CaptureWorkerState::Idle {
            return Err(CaptureWorkerError::NotRunning);
        }
        self.state = CaptureWorkerState::Running;
        Ok(())
    }

    /// Processes a batch through the session-bound shared inbox.
    ///
    /// Both producer and worker use try-lock access. If either side currently
    /// owns the inbox, this pass returns immediately instead of blocking the
    /// compositor or worker scheduler.
    pub fn process_inbox(
        &mut self,
        inbox: &CaptureFrameInbox,
    ) -> Result<CaptureBatchReport, CaptureWorkerError> {
        match inbox.try_with_state(self.session_id, |queue, closed| {
            let result = self.process_batch(queue);
            if self.state != CaptureWorkerState::Running {
                *closed = true;
            }
            result
        }) {
            Ok(result) => result,
            Err(error) => Err(match error {
                CaptureInboxError::WrongSession => CaptureWorkerError::InboxWrongSession,
                CaptureInboxError::Closed => CaptureWorkerError::InboxClosed,
                CaptureInboxError::Contended => CaptureWorkerError::InboxContended,
                CaptureInboxError::LockPoisoned => CaptureWorkerError::InboxUnavailable,
            }),
        }
    }

    /// Revalidates authorization once before touching the queue, then transfers
    /// at most the batch limit. A sink failure consumes only the frame already
    /// handed to that sink; later frames remain queued.
    pub fn process_batch(
        &mut self,
        queue: &mut CaptureFrameQueue,
    ) -> Result<CaptureBatchReport, CaptureWorkerError> {
        if self.state != CaptureWorkerState::Running {
            return Err(CaptureWorkerError::NotRunning);
        }

        if let Err(error) = self.authorizer.authorize_batch(self.session_id) {
            self.state = match error {
                CaptureWorkerAdapterError::AccessDenied => {
                    CaptureWorkerState::AuthorizationLost
                }
                CaptureWorkerAdapterError::Unavailable | CaptureWorkerAdapterError::Failed => {
                    CaptureWorkerState::Failed
                }
            };
            return Err(match error {
                CaptureWorkerAdapterError::AccessDenied => {
                    CaptureWorkerError::AuthorizationDenied
                }
                CaptureWorkerAdapterError::Unavailable => {
                    CaptureWorkerError::AuthorizationUnavailable
                }
                CaptureWorkerAdapterError::Failed => CaptureWorkerError::AuthorizationFailed,
            });
        }

        let mut delivered_frames = 0;
        while delivered_frames < self.batch_limit {
            let Some(frame) = queue.pop() else {
                break;
            };

            if let Err(error) = self.sink.write_frame(self.session_id, frame) {
                self.state = if error == CaptureWorkerAdapterError::AccessDenied {
                    CaptureWorkerState::AuthorizationLost
                } else {
                    CaptureWorkerState::Failed
                };
                return Err(match error {
                    CaptureWorkerAdapterError::AccessDenied => {
                        CaptureWorkerError::AuthorizationDenied
                    }
                    CaptureWorkerAdapterError::Unavailable => {
                        CaptureWorkerError::SinkUnavailable
                    }
                    CaptureWorkerAdapterError::Failed => CaptureWorkerError::SinkFailed,
                });
            }

            delivered_frames += 1;
            self.delivered_frames = self.delivered_frames.saturating_add(1);
        }

        Ok(CaptureBatchReport {
            delivered_frames,
            remaining_frames: queue.len(),
        })
    }

    /// Closes producer ingress before stopping the worker. If the inbox is
    /// currently in use, the caller must retry; the worker remains Running.
    /// Closes producer ingress only after all queued frames have been delivered.
    /// If the inbox is contended or still contains frames, the caller must retry.
    pub fn stop(
        &mut self,
        inbox: &CaptureFrameInbox,
    ) -> Result<(), CaptureWorkerError> {
        if self.state != CaptureWorkerState::Running {
            return Err(CaptureWorkerError::NotRunning);
        }

        inbox
            .try_with_state(self.session_id, |queue, closed| {
                if !queue.is_empty() {
                    return false;
                }
                *closed = true;
                true
            })
            .map_err(|error| match error {
                CaptureInboxError::WrongSession => CaptureWorkerError::InboxWrongSession,
                CaptureInboxError::Closed => CaptureWorkerError::InboxClosed,
                CaptureInboxError::Contended => CaptureWorkerError::InboxContended,
                CaptureInboxError::LockPoisoned => CaptureWorkerError::InboxUnavailable,
            })?
            .then_some(())
            .ok_or(CaptureWorkerError::InboxNotDrained)?;

        self.state = CaptureWorkerState::Stopped;
        Ok(())
    }

    pub const fn state(&self) -> CaptureWorkerState {
        self.state
    }

    pub const fn delivered_frames(&self) -> u64 {
        self.delivered_frames
    }

    pub const fn batch_limit(&self) -> usize {
        self.batch_limit
    }
}
