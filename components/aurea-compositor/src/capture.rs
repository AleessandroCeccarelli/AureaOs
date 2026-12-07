// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Session-scoped delivery of owned CPU frames from compositor adapters.
//!
//! This module is deliberately independent of Smithay and GPU resources. It
//! provides the final bounded handoff once a backend has completed readback;
//! it does not implement scene capture or GPU-to-CPU transfer.

use std::sync::Arc;

use aurea_desktop_api::application::{
    CaptureFrame, CaptureFrameInbox, CaptureFrameSubmitError, CaptureSessionId,
};

/// Non-blocking publisher for frames belonging to one authorized session.
///
/// The publisher owns no renderer, output, or GPU resource. Its inbox applies
/// session validation, bounded capacity and lock-contention backpressure.
#[derive(Clone)]
pub struct CompositorCapturePublisher {
    session_id: CaptureSessionId,
    inbox: Arc<CaptureFrameInbox>,
}

impl CompositorCapturePublisher {
    /// Binds this publisher to the inbox for exactly one capture session.
    pub fn new(inbox: Arc<CaptureFrameInbox>) -> Self {
        Self {
            session_id: inbox.session_id(),
            inbox,
        }
    }

    /// Returns the capture session this publisher is bound to.
    pub const fn session_id(&self) -> CaptureSessionId {
        self.session_id
    }

    /// Attempts to hand off one fully-owned CPU frame without waiting.
    ///
    /// A full queue or contended inbox drops the handoff attempt rather than
    /// delaying frame presentation. The caller retains responsibility for
    /// counting/reporting dropped frames.
    pub fn try_publish(
        &self,
        frame: CaptureFrame,
    ) -> Result<(), CaptureFrameSubmitError> {
        self.inbox.try_submit(self.session_id, frame)
    }

    /// Closes the session inbox so no further frames can be published.
    ///
    /// The capture worker remains responsible for draining queued frames and
    /// coordinating finalization before the session is stopped.
    pub fn close(&self) -> Result<(), aurea_desktop_api::application::CaptureInboxError> {
        self.inbox.close()
    }
}
