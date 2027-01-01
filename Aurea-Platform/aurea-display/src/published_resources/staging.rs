// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Joint, non-clonable staging of published framebuffer and mode resources.

use aurea_drm::{DrmFramebufferId, DrmPlaneId};
use aurea_kms::{KmsModeBlob, KmsOwnedGbmScanoutFramebuffer};

use crate::{DisplayPreparedResources, DisplayTargetRoute};

use super::{DisplayPublishedResourcePreflight, DisplayPublishedResourceRoute};

/// Both resource classes for one already-published route, held by one owner.
pub struct DisplayStagedPublishedRoute {
    route: DisplayPublishedResourceRoute,
    plane: DrmPlaneId,
    framebuffer: DrmFramebufferId,
    framebuffer_guard: KmsOwnedGbmScanoutFramebuffer,
    mode_blob: KmsModeBlob,
}

impl DisplayStagedPublishedRoute {
    pub const fn route(&self) -> DisplayTargetRoute {
        self.route.route()
    }
    pub const fn published_route(&self) -> DisplayPublishedResourceRoute {
        self.route
    }
    pub const fn plane(&self) -> DrmPlaneId {
        self.plane
    }
    pub const fn framebuffer(&self) -> DrmFramebufferId {
        self.framebuffer
    }
    pub fn mode_blob(&self) -> &KmsModeBlob {
        &self.mode_blob
    }

    pub fn into_parts(
        self,
    ) -> (
        DisplayPublishedResourceRoute,
        DrmPlaneId,
        DrmFramebufferId,
        KmsOwnedGbmScanoutFramebuffer,
        KmsModeBlob,
    ) {
        (
            self.route,
            self.plane,
            self.framebuffer,
            self.framebuffer_guard,
            self.mode_blob,
        )
    }
}

/// Owns both resource classes after extraction from the prepared transition.
#[derive(Debug)]
pub struct DisplayPublishedResourceStaging {
    identity: crate::DisplayTransitionIdentity,
    routes: Vec<DisplayStagedPublishedRoute>,
}

impl DisplayPublishedResourceStaging {
    /// Extracts both guards for every preflighted route. If extraction fails,
    /// all extracted resources are restored to their original route slots.
    /// Any guard that cannot be restored is returned in the error and remains
    /// owned; it is never silently dropped by this operation.
    pub fn stage(
        prepared: &mut DisplayPreparedResources<crate::DisplayPreparedKmsRouteResources>,
        preflight: &DisplayPublishedResourcePreflight,
    ) -> Result<Self, DisplayPublishedResourceStagingError> {
        if prepared.identity() != preflight.identity() {
            return Err(DisplayPublishedResourceStagingError::new(
                DisplayPublishedResourceStagingFailure::IdentityMismatch,
            ));
        }
        if !preflight.matches_prepared(prepared) {
            return Err(DisplayPublishedResourceStagingError::new(
                DisplayPublishedResourceStagingFailure::StalePreparedSnapshot,
            ));
        }

        // Reserve every staging and rollback destination before extracting
        // the first guard. A partial extraction must never depend on a later
        // allocation to preserve ownership.
        let route_capacity = preflight.routes().len();
        let mut staged = Vec::new();
        let mut error = DisplayPublishedResourceStagingError::new(
            DisplayPublishedResourceStagingFailure::CapacityReservation,
        );
        if staged.try_reserve_exact(route_capacity).is_err()
            || error
                .unresolved_framebuffers
                .try_reserve_exact(route_capacity)
                .is_err()
            || error
                .unresolved_mode_blobs
                .try_reserve_exact(route_capacity)
                .is_err()
        {
            return Err(error);
        }

        for published in preflight.routes() {
            let route = published.route();
            let framebuffer = match prepared.take_framebuffer_for_route(route) {
                Ok(parts) => parts,
                Err(_) => {
                    error.failure =
                        DisplayPublishedResourceStagingFailure::FramebufferExtraction(route);
                    return Err(restore_staged(prepared, staged, error));
                }
            };
            let mode_blob = match prepared.take_mode_blob_for_route(route) {
                Ok(blob) => blob,
                Err(_) => {
                    let (plane, framebuffer_id, guard) = framebuffer;
                    error.failure =
                        DisplayPublishedResourceStagingFailure::ModeBlobExtraction(route);
                    if let Err(guard) =
                        prepared.restore_framebuffer_for_route(route, plane, framebuffer_id, guard)
                    {
                        error
                            .unresolved_framebuffers
                            .push((route, plane, framebuffer_id, guard));
                    }
                    return Err(restore_staged(prepared, staged, error));
                }
            };
            let (plane, framebuffer_id, framebuffer_guard) = framebuffer;
            staged.push(DisplayStagedPublishedRoute {
                route: *published,
                plane,
                framebuffer: framebuffer_id,
                framebuffer_guard,
                mode_blob,
            });
        }

        Ok(Self {
            identity: preflight.identity(),
            routes: staged,
        })
    }

    pub const fn identity(&self) -> crate::DisplayTransitionIdentity {
        self.identity
    }
    pub fn routes(&self) -> &[DisplayStagedPublishedRoute] {
        &self.routes
    }
    pub fn into_routes(self) -> Vec<DisplayStagedPublishedRoute> {
        self.routes
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DisplayPublishedResourceStagingFailure {
    IdentityMismatch,
    StalePreparedSnapshot,
    FramebufferExtraction(DisplayTargetRoute),
    ModeBlobExtraction(DisplayTargetRoute),
    CapacityReservation,
}

/// Failed staging retains every resource that could not be put back.
pub struct DisplayPublishedResourceStagingError {
    failure: DisplayPublishedResourceStagingFailure,
    unresolved_framebuffers: Vec<(
        DisplayTargetRoute,
        DrmPlaneId,
        DrmFramebufferId,
        KmsOwnedGbmScanoutFramebuffer,
    )>,
    unresolved_mode_blobs: Vec<(DisplayTargetRoute, KmsModeBlob)>,
}

impl DisplayPublishedResourceStagingError {
    fn new(failure: DisplayPublishedResourceStagingFailure) -> Self {
        Self {
            failure,
            unresolved_framebuffers: Vec::new(),
            unresolved_mode_blobs: Vec::new(),
        }
    }

    pub const fn failure(&self) -> DisplayPublishedResourceStagingFailure {
        self.failure
    }
    pub fn unresolved_framebuffer_count(&self) -> usize {
        self.unresolved_framebuffers.len()
    }
    pub fn unresolved_mode_blob_count(&self) -> usize {
        self.unresolved_mode_blobs.len()
    }

    /// Transfers unresolved guards to a caller-owned recovery path.
    pub fn into_unresolved(
        self,
    ) -> (
        DisplayPublishedResourceStagingFailure,
        Vec<(
            DisplayTargetRoute,
            DrmPlaneId,
            DrmFramebufferId,
            KmsOwnedGbmScanoutFramebuffer,
        )>,
        Vec<(DisplayTargetRoute, KmsModeBlob)>,
    ) {
        (
            self.failure,
            self.unresolved_framebuffers,
            self.unresolved_mode_blobs,
        )
    }
}

impl std::fmt::Display for DisplayPublishedResourceStagingError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "published-resource staging failed ({:?}); {} framebuffer guard(s) and {} mode blob(s) remain unresolved",
            self.failure,
            self.unresolved_framebuffers.len(),
            self.unresolved_mode_blobs.len(),
        )
    }
}

impl std::error::Error for DisplayPublishedResourceStagingError {}

fn restore_staged(
    prepared: &mut DisplayPreparedResources<crate::DisplayPreparedKmsRouteResources>,
    staged: Vec<DisplayStagedPublishedRoute>,
    mut error: DisplayPublishedResourceStagingError,
) -> DisplayPublishedResourceStagingError {
    for entry in staged.into_iter().rev() {
        let (published, plane, framebuffer, guard, blob) = entry.into_parts();
        let route = published.route();
        if let Err(guard) = prepared.restore_framebuffer_for_route(route, plane, framebuffer, guard)
        {
            error
                .unresolved_framebuffers
                .push((route, plane, framebuffer, guard));
        }
        if let Err(blob) = prepared.restore_mode_blob_for_route(route, blob) {
            error.unresolved_mode_blobs.push((route, blob));
        }
    }
    error
}

impl std::fmt::Debug for DisplayStagedPublishedRoute {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DisplayStagedPublishedRoute")
            .field("route", &self.route)
            .field("plane", &self.plane)
            .field("framebuffer", &self.framebuffer)
            .field("mode_blob", &self.mode_blob)
            .finish_non_exhaustive()
    }
}

impl std::fmt::Debug for DisplayPublishedResourceStagingError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DisplayPublishedResourceStagingError")
            .field("failure", &self.failure)
            .field(
                "unresolved_framebuffer_count",
                &self.unresolved_framebuffers.len(),
            )
            .field(
                "unresolved_mode_blob_count",
                &self.unresolved_mode_blobs.len(),
            )
            .finish()
    }
}
