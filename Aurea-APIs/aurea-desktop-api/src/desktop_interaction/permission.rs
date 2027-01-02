// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

//! Redacted application-permission request projection for the trusted desktop UI.

use crate::application::{ApplicationCapability, PermissionScope};

/// Immutable, non-secret information required to explain one permission request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PermissionConsentPresentation {
    pub request_id: u64,
    pub application_id: String,
    pub capability: ApplicationCapability,
    pub scope: PermissionScope,
    /// Untrusted explanation supplied by the requesting application. The trusted
    /// consent UI must label it as an application-declared statement and must
    /// never present it as verified system policy or a guaranteed outcome.
    pub purpose: String,
}

/// Shared Shell-to-compositor projection of the single request currently shown.
#[derive(Debug, Clone, Default)]
pub struct PermissionConsentController {
    request: std::sync::Arc<std::sync::RwLock<Option<PermissionConsentPresentation>>>,
    revision: std::sync::Arc<std::sync::atomic::AtomicU64>,
}

impl PermissionConsentController {
    /// Publishes or clears the request displayed by the trusted system surface.
    pub fn set(&self, request: Option<PermissionConsentPresentation>) {
        let mut current = self
            .request
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if *current != request {
            *current = request;
            self.revision
                .fetch_add(1, std::sync::atomic::Ordering::Release);
        }
    }

    /// Monotonic generation used by the compositor to schedule a fresh frame.
    pub fn revision(&self) -> u64 {
        self.revision.load(std::sync::atomic::Ordering::Acquire)
    }

    /// Returns an owned snapshot suitable for one immutable render frame.
    pub fn snapshot(&self) -> Option<PermissionConsentPresentation> {
        self.request
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }
}

#[cfg(test)]
#[path = "../../tests/unit/desktop_interaction/permission_tests.rs"]
mod tests;
