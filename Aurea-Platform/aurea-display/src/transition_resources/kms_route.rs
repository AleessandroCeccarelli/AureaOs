// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Unique KMS resources prepared together for one physical Display route.

use aurea_kms::{KmsModeBlob, KmsOwnedGbmScanoutFramebuffer, LinuxDrmDevice};
use std::{error::Error, fmt, os::fd::AsFd};

use crate::{
    DisplayBoundNativeMode, DisplayDeviceDiscoverySnapshot, DisplayDeviceError,
    DisplayDeviceRuntime, DisplayPreparedKmsFramebuffer, DisplayTargetRoute,
    DisplayTransitionIdentity,
};

/// Failure while preparing one route from a snapshot-bound native mode.
#[derive(Debug)]
pub enum DisplayNativeRoutePreparationError {
    SnapshotMismatch,
    Blob(DisplayDeviceError),
    Route(DisplayPreparedKmsRouteError),
}

impl fmt::Display for DisplayNativeRoutePreparationError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::SnapshotMismatch => {
                formatter.write_str("native mode selection belongs to another discovery snapshot")
            }
            Self::Blob(error) => write!(formatter, "native mode blob creation failed: {error}"),
            Self::Route(error) => {
                write!(formatter, "native route resource binding failed: {error}")
            }
        }
    }
}

impl Error for DisplayNativeRoutePreparationError {}

/// Per-device factory: validates and binds a route's framebuffer and native
/// mode blob without transferring either guard on failure.
impl<R, G> DisplayDeviceRuntime<R, G> {
    pub fn prepare_native_kms_route_resources<D: AsFd>(
        &self,
        identity: DisplayTransitionIdentity,
        device: &LinuxDrmDevice<D>,
        snapshot: &DisplayDeviceDiscoverySnapshot,
        route: DisplayTargetRoute,
        framebuffer: DisplayPreparedKmsFramebuffer,
        selected_mode: DisplayBoundNativeMode,
    ) -> Result<
        DisplayPreparedKmsRouteResources,
        (
            DisplayNativeRoutePreparationError,
            DisplayPreparedKmsFramebuffer,
            Option<KmsModeBlob>,
        ),
    > {
        let selection = selected_mode.kms_selection();
        if selected_mode.catalog().device() != snapshot.device
            || selected_mode.catalog().discovery_revision() != snapshot.discovery_revision()
        {
            return Err((
                DisplayNativeRoutePreparationError::SnapshotMismatch,
                framebuffer,
                None,
            ));
        }

        let mode_blob = match self.create_native_mode_blob(device, selection, snapshot) {
            Ok(blob) => blob,
            Err(error) => {
                return Err((
                    DisplayNativeRoutePreparationError::Blob(error),
                    framebuffer,
                    None,
                ));
            }
        };

        match DisplayPreparedKmsRouteResources::new_for_native_selection(
            identity,
            route,
            framebuffer,
            mode_blob,
            selection,
        ) {
            Ok(resources) => Ok(resources),
            Err((error, framebuffer, mode_blob)) => Err((
                DisplayNativeRoutePreparationError::Route(error),
                framebuffer,
                Some(mode_blob),
            )),
        }
    }
}

/// A route's replacement framebuffer and mode blob, owned independently.
pub struct DisplayPreparedKmsRouteResources {
    route: DisplayTargetRoute,
    framebuffer: Option<DisplayPreparedKmsFramebuffer>,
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
    ) -> Result<
        Self,
        (
            DisplayPreparedKmsRouteError,
            DisplayPreparedKmsFramebuffer,
            KmsModeBlob,
        ),
    > {
        if route.device != identity.device() {
            return Err((
                DisplayPreparedKmsRouteError::RouteDeviceMismatch,
                framebuffer,
                mode_blob,
            ));
        }
        if mode_blob.device_identity() != identity.device() {
            return Err((
                DisplayPreparedKmsRouteError::ModeBlobDeviceMismatch,
                framebuffer,
                mode_blob,
            ));
        }
        if mode_blob.device_generation() != identity.device_generation() {
            return Err((
                DisplayPreparedKmsRouteError::ModeBlobGenerationMismatch,
                framebuffer,
                mode_blob,
            ));
        }
        Ok(Self {
            route,
            framebuffer: Some(framebuffer),
            mode_blob: Some(mode_blob),
        })
    }

    /// Binds a validated native mode blob to the exact connector route and
    /// logical/native timing selected for that route. Rejection preserves
    /// both owned resource guards.
    pub fn new_for_native_selection(
        identity: DisplayTransitionIdentity,
        route: DisplayTargetRoute,
        framebuffer: DisplayPreparedKmsFramebuffer,
        mode_blob: KmsModeBlob,
        selection: aurea_drm::DrmNativeModeSelection,
    ) -> Result<
        Self,
        (
            DisplayPreparedKmsRouteError,
            DisplayPreparedKmsFramebuffer,
            KmsModeBlob,
        ),
    > {
        let catalog = selection.catalog();
        if catalog.device() != identity.device() || route.device != identity.device() {
            return Err((
                DisplayPreparedKmsRouteError::RouteDeviceMismatch,
                framebuffer,
                mode_blob,
            ));
        }
        if catalog.device_generation() != identity.device_generation() {
            return Err((
                DisplayPreparedKmsRouteError::ModeBlobGenerationMismatch,
                framebuffer,
                mode_blob,
            ));
        }
        if catalog.connector() != route.connector
            || selection.width() != route.mode.width()
            || selection.height() != route.mode.height()
            || selection.refresh_millihz() != route.mode.refresh_millihz()
            || route.mode.native_timing() != Some(selection.timing())
        {
            return Err((
                DisplayPreparedKmsRouteError::NativeSelectionRouteMismatch,
                framebuffer,
                mode_blob,
            ));
        }
        if mode_blob.native_selection() != Some(selection) {
            return Err((
                DisplayPreparedKmsRouteError::NativeSelectionBlobMismatch,
                framebuffer,
                mode_blob,
            ));
        }
        Self::new(identity, route, framebuffer, mode_blob)
    }

    pub const fn route(&self) -> DisplayTargetRoute {
        self.route
    }

    pub fn framebuffer(&self) -> Option<&DisplayPreparedKmsFramebuffer> {
        self.framebuffer.as_ref()
    }

    /// Transfers the concrete guard after route publication. The caller must
    /// restore it if registration in the active framebuffer registry fails.
    pub fn take_framebuffer(&mut self) -> Option<DisplayPreparedKmsFramebuffer> {
        self.framebuffer.take()
    }

    pub fn restore_framebuffer(
        &mut self,
        framebuffer: DisplayPreparedKmsFramebuffer,
    ) -> Result<(), DisplayPreparedKmsFramebuffer> {
        if self.framebuffer.is_some() {
            return Err(framebuffer);
        }
        self.framebuffer = Some(framebuffer);
        Ok(())
    }

    pub fn mode_blob(&self) -> Option<&KmsModeBlob> {
        self.mode_blob.as_ref()
    }

    /// Restores a mode blob after a rejected batch promotion. The slot is
    /// empty precisely because the caller previously transferred this route's
    /// blob from this resource.
    pub fn restore_mode_blob(&mut self, blob: KmsModeBlob) -> Result<(), KmsModeBlob> {
        if self.mode_blob.is_some() {
            return Err(blob);
        }
        self.mode_blob = Some(blob);
        Ok(())
    }

    /// Transfers only the mode blob; the framebuffer remains owned by this
    /// prepared route resource until its independent retirement boundary.
    pub fn take_mode_blob(&mut self) -> Option<KmsModeBlob> {
        self.mode_blob.take()
    }

    pub fn into_parts(
        self,
    ) -> (
        DisplayTargetRoute,
        Option<DisplayPreparedKmsFramebuffer>,
        Option<KmsModeBlob>,
    ) {
        (self.route, self.framebuffer, self.mode_blob)
    }
}

/// Why a prepared route's mode blob was rejected.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DisplayPreparedKmsRouteError {
    RouteDeviceMismatch,
    ModeBlobDeviceMismatch,
    ModeBlobGenerationMismatch,
    NativeSelectionRouteMismatch,
    NativeSelectionBlobMismatch,
}

impl std::fmt::Display for DisplayPreparedKmsRouteError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::RouteDeviceMismatch => {
                formatter.write_str("prepared route belongs to another DRM device")
            }
            Self::ModeBlobDeviceMismatch => {
                formatter.write_str("mode blob belongs to another DRM device")
            }
            Self::ModeBlobGenerationMismatch => {
                formatter.write_str("mode blob belongs to another DRM device generation")
            }
            Self::NativeSelectionRouteMismatch => formatter.write_str(
                "native mode selection does not identify this connector route and timing",
            ),
            Self::NativeSelectionBlobMismatch => formatter
                .write_str("mode blob was not created from this exact native mode selection"),
        }
    }
}

impl std::error::Error for DisplayPreparedKmsRouteError {}

impl DisplayPreparedKmsRouteResources {
    pub fn take_framebuffer_guard(
        &mut self,
    ) -> Option<(
        aurea_drm::DrmPlaneId,
        aurea_drm::DrmFramebufferId,
        KmsOwnedGbmScanoutFramebuffer,
    )> {
        self.framebuffer
            .take()
            .map(DisplayPreparedKmsFramebuffer::into_parts)
    }

    pub fn restore_framebuffer_guard(
        &mut self,
        plane: aurea_drm::DrmPlaneId,
        framebuffer: aurea_drm::DrmFramebufferId,
        guard: KmsOwnedGbmScanoutFramebuffer,
    ) -> Result<(), KmsOwnedGbmScanoutFramebuffer> {
        if self.framebuffer.is_some() {
            return Err(guard);
        }
        self.framebuffer = Some(DisplayPreparedKmsFramebuffer::from_parts(
            plane,
            framebuffer,
            guard,
        ));
        Ok(())
    }
}
