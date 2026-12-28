// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Complete set of replacement resources for one serialized route transition.

use crate::{DisplayRouteTransitionPlan, DisplayTargetRoute};

use super::{DisplayPreparedOutputResource, DisplayPreparedResourcesError};
use crate::DisplayTransitionIdentity;

/// Owns every replacement resource required by one route transition.
///
/// Exactly one entry is required for every addition/reconfiguration in the
/// plan, and no entry is permitted for unchanged routes or removals. The
/// resource value is opaque to Display; its concrete owner defines creation,
/// synchronization and destruction semantics.
#[derive(Debug)]
pub struct DisplayPreparedResources<R> {
    identity: DisplayTransitionIdentity,
    resources: Vec<DisplayPreparedOutputResource<R>>,
}

impl<R> DisplayPreparedResources<R> {
    /// Validates route coverage without taking ownership of prepared resources.
    ///
    /// This lets a multi-device coordinator validate every device partition
    /// before mutating any transition slot.
    pub fn validate_routes(
        plan: &DisplayRouteTransitionPlan,
        routes: &[DisplayTargetRoute],
    ) -> Result<(), DisplayPreparedResourcesError> {
        let mut expected: Vec<DisplayTargetRoute> = plan
            .additions
            .iter()
            .map(|addition| addition.route)
            .chain(plan.reconfigurations.iter().map(|change| change.route))
            .collect();
        expected.sort_by_key(|route| (route.device, route.connector));

        for pair in expected.windows(2) {
            if pair[0].device == pair[1].device && pair[0].connector == pair[1].connector {
                return Err(DisplayPreparedResourcesError::DuplicatePlannedRoute {
                    device: pair[0].device,
                    connector: pair[0].connector,
                });
            }
        }

        let mut actual = routes.to_vec();
        actual.sort_by_key(|route| (route.device, route.connector));
        for pair in actual.windows(2) {
            if pair[0].device == pair[1].device && pair[0].connector == pair[1].connector {
                return Err(DisplayPreparedResourcesError::DuplicateResourceRoute {
                    device: pair[0].device,
                    connector: pair[0].connector,
                });
            }
        }

        let mut expected_iter = expected.iter();
        let mut actual_iter = actual.iter();
        loop {
            match (expected_iter.next(), actual_iter.next()) {
                (Some(expected_route), Some(actual_route)) => {
                    let expected_key = (expected_route.device, expected_route.connector);
                    let actual_key = (actual_route.device, actual_route.connector);
                    if actual_key < expected_key {
                        return Err(DisplayPreparedResourcesError::UnexpectedResource {
                            device: actual_key.0,
                            connector: actual_key.1,
                        });
                    }
                    if expected_key < actual_key {
                        return Err(DisplayPreparedResourcesError::MissingResource {
                            device: expected_key.0,
                            connector: expected_key.1,
                        });
                    }
                    if *expected_route != *actual_route {
                        return Err(DisplayPreparedResourcesError::RouteMismatch {
                            device: expected_key.0,
                            connector: expected_key.1,
                        });
                    }
                }
                (Some(route), None) => {
                    return Err(DisplayPreparedResourcesError::MissingResource {
                        device: route.device,
                        connector: route.connector,
                    });
                }
                (None, Some(route)) => {
                    return Err(DisplayPreparedResourcesError::UnexpectedResource {
                        device: route.device,
                        connector: route.connector,
                    });
                }
                (None, None) => break,
            }
        }

        Ok(())
    }

    pub fn new(
        identity: DisplayTransitionIdentity,
        plan: &DisplayRouteTransitionPlan,
        resources: Vec<DisplayPreparedOutputResource<R>>,
    ) -> Result<Self, DisplayPreparedResourcesError> {
        let mut expected: Vec<DisplayTargetRoute> = plan
            .additions
            .iter()
            .map(|addition| addition.route)
            .chain(plan.reconfigurations.iter().map(|change| change.route))
            .collect();
        expected.sort_by_key(|route| (route.device, route.connector));

        for pair in expected.windows(2) {
            if pair[0].device == pair[1].device && pair[0].connector == pair[1].connector {
                return Err(DisplayPreparedResourcesError::DuplicatePlannedRoute {
                    device: pair[0].device,
                    connector: pair[0].connector,
                });
            }
        }

        let mut resources = resources;
        resources.sort_by_key(|entry| (entry.route().device, entry.route().connector));
        for pair in resources.windows(2) {
            if pair[0].route().device == pair[1].route().device
                && pair[0].route().connector == pair[1].route().connector
            {
                return Err(DisplayPreparedResourcesError::DuplicateResourceRoute {
                    device: pair[0].route().device,
                    connector: pair[0].route().connector,
                });
            }
        }

        let mut expected_iter = expected.iter();
        let mut resource_iter = resources.iter();
        loop {
            match (expected_iter.next(), resource_iter.next()) {
                (Some(expected_route), Some(resource)) => {
                    let expected_key = (expected_route.device, expected_route.connector);
                    let actual_key = (resource.route().device, resource.route().connector);
                    if actual_key < expected_key {
                        return Err(DisplayPreparedResourcesError::UnexpectedResource {
                            device: actual_key.0,
                            connector: actual_key.1,
                        });
                    }
                    if expected_key < actual_key {
                        return Err(DisplayPreparedResourcesError::MissingResource {
                            device: expected_key.0,
                            connector: expected_key.1,
                        });
                    }
                    if *expected_route != resource.route() {
                        return Err(DisplayPreparedResourcesError::RouteMismatch {
                            device: expected_key.0,
                            connector: expected_key.1,
                        });
                    }
                }
                (Some(expected_route), None) => {
                    return Err(DisplayPreparedResourcesError::MissingResource {
                        device: expected_route.device,
                        connector: expected_route.connector,
                    });
                }
                (None, Some(resource)) => {
                    return Err(DisplayPreparedResourcesError::UnexpectedResource {
                        device: resource.route().device,
                        connector: resource.route().connector,
                    });
                }
                (None, None) => break,
            }
        }

        Ok(Self {
            identity,
            resources,
        })
    }

    pub const fn identity(&self) -> DisplayTransitionIdentity {
        self.identity
    }
    pub fn resources(&self) -> &[DisplayPreparedOutputResource<R>] {
        &self.resources
    }
    pub fn resources_mut(&mut self) -> &mut [DisplayPreparedOutputResource<R>] {
        &mut self.resources
    }
    pub fn into_resources(self) -> Vec<DisplayPreparedOutputResource<R>> {
        self.resources
    }

    pub(crate) fn matches_plan(
        &self,
        identity: DisplayTransitionIdentity,
        plan: &DisplayRouteTransitionPlan,
    ) -> Result<(), DisplayPreparedResourcesError> {
        if self.identity != identity {
            return Err(DisplayPreparedResourcesError::TransitionIdentityMismatch {
                expected: identity,
                actual: self.identity,
            });
        }
        let mut expected: Vec<DisplayTargetRoute> = plan
            .additions
            .iter()
            .map(|addition| addition.route)
            .chain(plan.reconfigurations.iter().map(|change| change.route))
            .collect();
        expected.sort_by_key(|route| (route.device, route.connector));
        if expected.len() != self.resources.len() {
            if let Some(route) = expected.get(self.resources.len()) {
                return Err(DisplayPreparedResourcesError::MissingResource {
                    device: route.device,
                    connector: route.connector,
                });
            }
            if let Some(resource) = self.resources.get(expected.len()) {
                return Err(DisplayPreparedResourcesError::UnexpectedResource {
                    device: resource.route().device,
                    connector: resource.route().connector,
                });
            }
        }
        for (expected_route, resource) in expected.iter().zip(self.resources.iter()) {
            if expected_route.device != resource.route().device
                || expected_route.connector != resource.route().connector
            {
                return Err(DisplayPreparedResourcesError::RouteMismatch {
                    device: expected_route.device,
                    connector: expected_route.connector,
                });
            }
            if *expected_route != resource.route() {
                return Err(DisplayPreparedResourcesError::RouteMismatch {
                    device: expected_route.device,
                    connector: expected_route.connector,
                });
            }
        }
        Ok(())
    }
}

impl DisplayPreparedResources<super::DisplayPreparedKmsRouteResources> {
    /// Transfers the mode blob for one exact route while retaining its
    /// framebuffer guard in the transition resource set.
    pub fn take_mode_blob_for_route(
        &mut self,
        route: DisplayTargetRoute,
    ) -> Result<aurea_kms::KmsModeBlob, DisplayPreparedResourcesError> {
        let Some(entry) = self
            .resources
            .iter_mut()
            .find(|entry| entry.route() == route)
        else {
            return Err(DisplayPreparedResourcesError::MissingResource {
                device: route.device,
                connector: route.connector,
            });
        };
        entry.resource_mut().take_mode_blob().ok_or(
            DisplayPreparedResourcesError::ModeBlobAlreadyTransferred {
                device: route.device,
                connector: route.connector,
            },
        )
    }
}

impl DisplayPreparedResources<super::DisplayPreparedKmsRouteResources> {
    /// Restores a mode blob to the exact route after batch-owner rejection.
    pub fn restore_mode_blob_for_route(
        &mut self,
        route: DisplayTargetRoute,
        blob: aurea_kms::KmsModeBlob,
    ) -> Result<(), aurea_kms::KmsModeBlob> {
        let Some(entry) = self
            .resources
            .iter_mut()
            .find(|entry| entry.route() == route)
        else {
            return Err(blob);
        };
        entry.resource_mut().restore_mode_blob(blob)
    }
}

impl DisplayPreparedResources<super::DisplayPreparedKmsRouteResources> {
    /// Transfers the exact route's framebuffer guard for registration after
    /// publication. The caller must restore it if registry insertion fails.
    pub fn take_framebuffer_for_route(
        &mut self,
        route: DisplayTargetRoute,
    ) -> Result<
        (
            aurea_drm::DrmPlaneId,
            aurea_drm::DrmFramebufferId,
            aurea_kms::KmsOwnedGbmScanoutFramebuffer,
        ),
        DisplayPreparedResourcesError,
    > {
        let Some(entry) = self
            .resources
            .iter_mut()
            .find(|entry| entry.route() == route)
        else {
            return Err(DisplayPreparedResourcesError::MissingResource {
                device: route.device,
                connector: route.connector,
            });
        };
        entry.resource_mut().take_framebuffer_guard().ok_or(
            DisplayPreparedResourcesError::FramebufferAlreadyTransferred {
                device: route.device,
                connector: route.connector,
            },
        )
    }

    /// Restores a guard after a failed active-registry insertion.
    pub fn restore_framebuffer_for_route(
        &mut self,
        route: DisplayTargetRoute,
        plane: aurea_drm::DrmPlaneId,
        framebuffer: aurea_drm::DrmFramebufferId,
        guard: aurea_kms::KmsOwnedGbmScanoutFramebuffer,
    ) -> Result<(), aurea_kms::KmsOwnedGbmScanoutFramebuffer> {
        let Some(entry) = self
            .resources
            .iter_mut()
            .find(|entry| entry.route() == route)
        else {
            return Err(guard);
        };
        entry
            .resource_mut()
            .restore_framebuffer_guard(plane, framebuffer, guard)
    }
}
