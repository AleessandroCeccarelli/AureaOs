// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Capture Runtime
// Copyright (C) 2026 Alessandro Ceccarelli

//! Backend-independent orchestration of capture sessions and source lifetimes.
//!
//! Concrete compositor and PipeWire adapters implement CaptureSourceController.
//! This module owns sequencing only; it does not acquire pixels, audio or files.

use std::sync::Arc;

use crate::{
    CaptureCoordinator, CaptureError, CapturePermissionGrant, CaptureRequest, CaptureSession,
    CaptureSessionId, CaptureSessionState,
};

/// Errors reported by a concrete capture source adapter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CaptureSourceError {
    Unavailable,
    PermissionLost,
    ResourceBusy,
    IoFailure,
}

/// Boundary implemented by compositor and audio source adapters.
///
/// Methods must be safe to call from the capture service worker. Stop must
/// synchronously release all resources owned by the session before returning.
pub trait CaptureSourceController: Send + Sync {
    fn start_sources(
        &self,
        session_id: CaptureSessionId,
        request: CaptureRequest,
        grant: CapturePermissionGrant,
    ) -> Result<(), CaptureSourceError>;

    fn pause_sources(&self, session_id: CaptureSessionId) -> Result<(), CaptureSourceError>;

    fn resume_sources(&self, session_id: CaptureSessionId) -> Result<(), CaptureSourceError>;

    fn stop_sources(&self, session_id: CaptureSessionId) -> Result<(), CaptureSourceError>;
}

/// Result of sequencing or source-adapter operations.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CaptureRuntimeError {
    Capture(CaptureError),
    SourceStartFailed,
    SourcePauseFailed,
    SourceResumeFailed,
    SourceShutdownFailed,
}

impl From<CaptureError> for CaptureRuntimeError {
    fn from(error: CaptureError) -> Self {
        Self::Capture(error)
    }
}

/// Single-session runtime coordinating the state machine and source adapter.
pub struct CaptureRuntime {
    coordinator: CaptureCoordinator,
    sources: Arc<dyn CaptureSourceController>,
}

impl CaptureRuntime {
    pub fn new(sources: Arc<dyn CaptureSourceController>) -> Self {
        Self {
            coordinator: CaptureCoordinator::new(),
            sources,
        }
    }

    /// Reserves the single interactive capture slot.
    pub fn begin(
        &mut self,
        request: CaptureRequest,
    ) -> Result<CaptureSessionId, CaptureRuntimeError> {
        self.coordinator.begin(request).map_err(Into::into)
    }

    /// Applies a previously authorized grant and starts the requested sources.
    pub fn authorize_and_start(
        &mut self,
        session_id: CaptureSessionId,
        grant: CapturePermissionGrant,
    ) -> Result<(), CaptureRuntimeError> {
        let session = self.active_session(session_id)?;
        self.coordinator.authorize(session_id, grant)?;

        if self
            .sources
            .start_sources(session_id, session.request(), grant)
            .is_err()
        {
            // A failed start may have opened only some sources. Always attempt
            // cleanup before reporting failure and mark the session terminal.
            let cleanup = self.sources.stop_sources(session_id);
            self.coordinator.fail(session_id)?;
            if cleanup.is_err() {
                return Err(CaptureRuntimeError::SourceShutdownFailed);
            }
            return Err(CaptureRuntimeError::SourceStartFailed);
        }

        self.coordinator.start(session_id)?;
        Ok(())
    }

    pub fn pause(&mut self, session_id: CaptureSessionId) -> Result<(), CaptureRuntimeError> {
        let session = self.active_session(session_id)?;
        if session.state() != CaptureSessionState::Capturing {
            return Err(CaptureRuntimeError::Capture(
                CaptureError::InvalidTransition,
            ));
        }
        self.sources
            .pause_sources(session_id)
            .map_err(|_| CaptureRuntimeError::SourcePauseFailed)?;
        self.coordinator.pause(session_id)?;
        Ok(())
    }

    pub fn resume(&mut self, session_id: CaptureSessionId) -> Result<(), CaptureRuntimeError> {
        let session = self.active_session(session_id)?;
        if session.state() != CaptureSessionState::Paused {
            return Err(CaptureRuntimeError::Capture(
                CaptureError::InvalidTransition,
            ));
        }
        self.sources
            .resume_sources(session_id)
            .map_err(|_| CaptureRuntimeError::SourceResumeFailed)?;
        self.coordinator.resume(session_id)?;
        Ok(())
    }

    /// Stops sources and finalizes the state transition.
    pub fn stop(&mut self, session_id: CaptureSessionId) -> Result<(), CaptureRuntimeError> {
        let session = self.active_session(session_id)?;
        if !matches!(
            session.state(),
            CaptureSessionState::Capturing | CaptureSessionState::Paused
        ) {
            return Err(CaptureRuntimeError::Capture(
                CaptureError::InvalidTransition,
            ));
        }
        self.sources
            .stop_sources(session_id)
            .map_err(|_| CaptureRuntimeError::SourceShutdownFailed)?;
        self.coordinator.begin_finalization(session_id)?;
        self.coordinator.complete(session_id)?;
        Ok(())
    }

    /// Cancels a pending or active operation after releasing its sources.
    pub fn cancel(&mut self, session_id: CaptureSessionId) -> Result<(), CaptureRuntimeError> {
        let session = self.active_session(session_id)?;
        if matches!(
            session.state(),
            CaptureSessionState::Capturing | CaptureSessionState::Paused
        ) {
            self.sources
                .stop_sources(session_id)
                .map_err(|_| CaptureRuntimeError::SourceShutdownFailed)?;
        }
        self.coordinator.cancel(session_id)?;
        Ok(())
    }

    /// Stops all sources before recording permission revocation in the state.
    pub fn revoke(&mut self, session_id: CaptureSessionId) -> Result<(), CaptureRuntimeError> {
        self.active_session(session_id)?;
        self.sources
            .stop_sources(session_id)
            .map_err(|_| CaptureRuntimeError::SourceShutdownFailed)?;
        self.coordinator.revoke_authorization(session_id)?;
        Ok(())
    }

    pub fn session(&self) -> Option<CaptureSession> {
        self.coordinator.session()
    }

    fn active_session(
        &self,
        session_id: CaptureSessionId,
    ) -> Result<CaptureSession, CaptureRuntimeError> {
        self.coordinator
            .session()
            .filter(|session| session.id() == session_id)
            .ok_or(CaptureRuntimeError::Capture(CaptureError::NoActiveSession))
    }
}
