// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — capture worker authorization adapter
// Copyright (C) 2026 Alessandro Ceccarelli

//! Operation-time permission checks for capture frame batches.

use std::sync::Arc;

use aurea_capture::{
    AudioCaptureMode, CaptureBatchAuthorizer, CaptureKind, CaptureRequest,
    CaptureSessionId, CaptureSourceController, CaptureWorkerAdapterError,
};

use super::{ApplicationCapability, AuthenticatedApplication, PermissionBroker};

/// Rechecks the exact capabilities required by one capture request before each
/// worker batch and stops its sources immediately when authorization is lost.
pub struct BrokerCaptureBatchAuthorizer {
    broker: Arc<dyn PermissionBroker>,
    sources: Arc<dyn CaptureSourceController>,
    caller: AuthenticatedApplication,
    request: CaptureRequest,
}

impl BrokerCaptureBatchAuthorizer {
    pub fn new(
        broker: Arc<dyn PermissionBroker>,
        sources: Arc<dyn CaptureSourceController>,
        caller: AuthenticatedApplication,
        request: CaptureRequest,
    ) -> Self {
        Self {
            broker,
            sources,
            caller,
            request,
        }
    }

    fn has_grant(
        &self,
        capability: ApplicationCapability,
    ) -> Result<bool, CaptureWorkerAdapterError> {
        self.broker
            .has_active_grant(&self.caller, capability)
            .map_err(|_| CaptureWorkerAdapterError::Unavailable)
    }

    fn required_grants_active(&self) -> Result<bool, CaptureWorkerAdapterError> {
        if !self.has_grant(ApplicationCapability::ScreenCapture)? {
            return Ok(false);
        }

        match self.request.kind() {
            CaptureKind::Screenshot => Ok(true),
            CaptureKind::Recording { audio } => match audio {
                AudioCaptureMode::None => Ok(true),
                AudioCaptureMode::System => {
                    self.has_grant(ApplicationCapability::AudioCapture)
                }
                AudioCaptureMode::Microphone => {
                    self.has_grant(ApplicationCapability::MicrophoneCapture)
                }
                AudioCaptureMode::SystemAndMicrophone => {
                    let system = self.has_grant(ApplicationCapability::AudioCapture)?;
                    let microphone = self.has_grant(ApplicationCapability::MicrophoneCapture)?;
                    Ok(system && microphone)
                }
            },
        }
    }
}

impl CaptureBatchAuthorizer for BrokerCaptureBatchAuthorizer {
    fn authorize_batch(
        &self,
        session_id: CaptureSessionId,
    ) -> Result<(), CaptureWorkerAdapterError> {
        match self.required_grants_active() {
            Ok(true) => Ok(()),
            Ok(false) => {
                self.sources
                    .stop_sources(session_id)
                    .map_err(|_| CaptureWorkerAdapterError::Unavailable)?;
                Err(CaptureWorkerAdapterError::AccessDenied)
            }
            Err(error) => {
                // A broker outage is fail-closed. Stop source access before
                // reporting the authorization service as unavailable.
                self.sources
                    .stop_sources(session_id)
                    .map_err(|_| CaptureWorkerAdapterError::Unavailable)?;
                Err(error)
            }
        }
    }
}
