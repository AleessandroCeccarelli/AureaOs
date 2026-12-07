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
    AudioCaptureMode, CaptureError, CaptureKind, CapturePermissionGrant, CaptureRequest,
};

use super::{ApplicationCapability, AuthenticatedApplication, PermissionBroker};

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
