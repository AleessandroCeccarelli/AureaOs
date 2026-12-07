// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — authenticated capture authorization
// Copyright (C) 2026 Alessandro Ceccarelli

//! Operation-time permission checks for screenshot and recording requests.
//!
//! Screen and audio capture are independent capabilities. This adapter only
//! produces the capture core's authorization value; it does not open devices,
//! acquire frames or audio streams. A capture service must call it immediately
//! before starting a source and must stop active sources when grants are revoked.

use std::sync::Arc;

use aurea_capture::{
    AudioCaptureMode, CaptureCoordinator, CaptureError, CaptureKind, CapturePermissionGrant,
    CaptureRequest, CaptureSessionId,
};

use super::{ApplicationCapability, AuthenticatedApplication, PermissionBroker};

/// Runtime hook used to synchronously stop and release capture sources.
/// Implementations must close screen/audio streams and release source handles.
pub trait CaptureSourceController: Send + Sync {
    fn stop_sources(&self, session_id: CaptureSessionId) -> Result<(), CaptureError>;
}

/// Checks the current broker grants required by a capture request.
pub struct AuthorizedCaptureProvider {
    broker: Arc<dyn PermissionBroker>,
}

impl AuthorizedCaptureProvider {
    pub fn new(broker: Arc<dyn PermissionBroker>) -> Self {
        Self { broker }
    }

    /// Returns the narrowly scoped grant required to authorize this request.
    ///
    /// Missing grants, broker failures and policy failures all deny capture.
    /// No permission decision is cached by this adapter.
    pub fn authorize_for(
        &self,
        caller: &AuthenticatedApplication,
        request: CaptureRequest,
    ) -> Result<CapturePermissionGrant, CaptureError> {
        let screen = self.has_grant(caller, ApplicationCapability::ScreenCapture)?;
        if !screen {
            return Err(CaptureError::PermissionDenied);
        }

        let (system_audio, microphone) = match request.kind() {
            CaptureKind::Screenshot => (false, false),
            CaptureKind::Recording { audio } => match audio {
                AudioCaptureMode::None => (false, false),
                AudioCaptureMode::System => (
                    self.has_grant(caller, ApplicationCapability::AudioCapture)?,
                    false,
                ),
                AudioCaptureMode::Microphone => (
                    false,
                    self.has_grant(caller, ApplicationCapability::MicrophoneCapture)?,
                ),
                AudioCaptureMode::SystemAndMicrophone => {
                    let system_audio_granted =
                        self.has_grant(caller, ApplicationCapability::AudioCapture)?;
                    let microphone_granted =
                        self.has_grant(caller, ApplicationCapability::MicrophoneCapture)?;
                    (system_audio_granted, microphone_granted)
                }
            },
        };

        Ok(CapturePermissionGrant::new(
            screen,
            system_audio,
            microphone,
        ))
    }

    /// Revalidates grants during an active session and coordinates revocation.
    /// Call before accepting each frame/audio batch. On revocation, the
    /// coordinator enters Revoked and all active sources are stopped.
    pub fn revalidate_session_for(
        &self,
        caller: &AuthenticatedApplication,
        request: CaptureRequest,
        session_id: CaptureSessionId,
        coordinator: &mut CaptureCoordinator,
        sources: &dyn CaptureSourceController,
    ) -> Result<(), CaptureError> {
        // Bind the checked request to the exact active session. Never allow a
        // caller to revalidate a different source/audio request under this ID.
        let active = coordinator.session().ok_or(CaptureError::NoActiveSession)?;
        if active.id() != session_id || active.request() != request {
            return Err(CaptureError::InvalidTransition);
        }

        // Broker errors are treated exactly like a missing grant: fail closed.
        let screen_allowed = self
            .has_grant(caller, ApplicationCapability::ScreenCapture)
            .unwrap_or(false);
        let (system_audio_allowed, microphone_allowed) = match request.kind() {
            CaptureKind::Screenshot => (true, true),
            CaptureKind::Recording { audio } => match audio {
                AudioCaptureMode::None => (true, true),
                AudioCaptureMode::System => (
                    self.has_grant(caller, ApplicationCapability::AudioCapture)
                        .unwrap_or(false),
                    true,
                ),
                AudioCaptureMode::Microphone => (
                    true,
                    self.has_grant(caller, ApplicationCapability::MicrophoneCapture)
                        .unwrap_or(false),
                ),
                AudioCaptureMode::SystemAndMicrophone => (
                    self.has_grant(caller, ApplicationCapability::AudioCapture)
                        .unwrap_or(false),
                    self.has_grant(caller, ApplicationCapability::MicrophoneCapture)
                        .unwrap_or(false),
                ),
            },
        };

        if screen_allowed && system_audio_allowed && microphone_allowed {
            return Ok(());
        }

        // Stop sources first. If shutdown fails, leave the coordinator state
        // unchanged so the service can retry cleanup; it must not accept data
        // while handling SourceShutdownFailed.
        sources
            .stop_sources(session_id)
            .map_err(|_| CaptureError::SourceShutdownFailed)?;
        coordinator.revoke_authorization(session_id)?;
        Err(CaptureError::PermissionRevoked)
    }

    fn has_grant(
        &self,
        caller: &AuthenticatedApplication,
        capability: ApplicationCapability,
    ) -> Result<bool, CaptureError> {
        self.broker
            .has_active_grant(caller, capability)
            .map_err(|_| CaptureError::PermissionDenied)
    }
}
