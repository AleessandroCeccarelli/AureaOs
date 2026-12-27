// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Unique KMS resources prepared together for one physical Display route.

use aurea_kms::KmsModeBlob;

use crate::{DisplayPreparedKmsFramebuffer, DisplayTargetRoute, DisplayTransitionIdentity};

/// A route's replacement framebuffer and mode blob, owned independently.
pub struct DisplayPreparedKmsRouteResources {
    route: DisplayTargetRoute,
    framebuffer: DisplayPreparedKmsFramebuffer,
    mode_blob: Option<KmsModeBlob>,
}

impl DisplayPreparedKmsRouteResources {
    /// Binds resources only when the mode blob belongs to this transition's
    /// exact device incarnation. Rejection returns both guards unchanged.
    pub fn new(
        identity: DisplayTransitionIdentity,
        route: DisplayTargetRoute,
        framebuffer: DisplayPreparedKmsFramebuffer,
        mode_blob: KmsModeBlob,
    ) -> Result<Self, (DisplayPreparedKmsRouteError, DisplayPreparedKmsFramebuffer, KmsModeBlob)> {
        if route.device != identity.device() {
            return Err((DisplayPreparedKmsRouteError::RouteDeviceMismatch, framebuffer, mode_blob));
        }
        if mode_blob.device_identity() != identity.device() {
            return Err((DisplayPreparedKmsRouteError::ModeBlobDeviceMismatch, framebuffer, mode_blob));
        }
        if mode_blob.device_generation() != identity.device_generation() {
            return Err((DisplayPreparedKmsRouteError::ModeBlobGenerationMismatch, framebuffer, mode_blob));
        }
        Ok(Self { route, framebuffer, mode_blob: Some(mode_blob) })
    }

    pub const fn route(&self) -> DisplayTargetRoute {
        self.route
    }

    pub const fn framebuffer(&self) -> &DisplayPreparedKmsFramebuffer {
        &self.framebuffer
    }

    pub fn mode_blob(&self) -> Option<&KmsModeBlob> {
        self.mode_blob.as_ref()
    }

    /// Transfers only the mode blob; the framebuffer remains owned by this
    /// prepared route resource until its independent retirement boundary.
    pub fn take_mode_blob(&mut self) -> Option<KmsModeBlob> {
        self.mode_blob.take()
    }

    pub fn into_parts(self) -> (DisplayTargetRoute, DisplayPreparedKmsFramebuffer, Option<KmsModeBlob>) {
        (self.route, self.framebuffer, self.mode_blob)
    }
}

/// Why a prepared route's mode blob was rejected.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DisplayPreparedKmsRouteError {
    RouteDeviceMismatch,
    ModeBlobDeviceMismatch,
    ModeBlobGenerationMismatch,
}

impl std::fmt::Display for DisplayPreparedKmsRouteError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::RouteDeviceMismatch => formatter.write_str("prepared route belongs to another DRM device"),
            Self::ModeBlobDeviceMismatch => formatter.write_str("mode blob belongs to another DRM device"),
            Self::ModeBlobGenerationMismatch => formatter.write_str("mode blob belongs to another DRM device generation"),
        }
    }
}

impl std::error::Error for DisplayPreparedKmsRouteError {}
