// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

//! Power confirmation presentation shared by Shell and compositor.

/// Immutable semantic content for the native power-confirmation surface.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PowerConfirmationPresentation {
    pub action: PowerAction,
    pub state: PowerRequestState,
}

/// Shared Shell-to-compositor projection of the current power request.
#[derive(Debug, Clone, Default)]
pub struct PowerConfirmationController {
    request: std::sync::Arc<std::sync::RwLock<Option<PowerConfirmationPresentation>>>,
}

impl PowerConfirmationController {
    /// Publishes the latest request state for immutable render-frame capture.
    pub fn set(&self, request: Option<PowerConfirmationPresentation>) {
        *self
            .request
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = request;
    }

    /// Returns the latest owned presentation snapshot.
    pub fn snapshot(&self) -> Option<PowerConfirmationPresentation> {
        *self
            .request
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

/// Sanitized Bluetooth adapter row for the native Settings render snapshot.
