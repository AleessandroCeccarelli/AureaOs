// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Read-only validation of the complete framebuffer and mode-blob handoff.

use std::collections::HashSet;

use aurea_drm::{DrmConnectorId, DrmCrtcId, DrmFramebufferId};
use aurea_kms::{KmsOwnedGbmScanoutFramebuffer, KmsPresentationTargetId};

use crate::{
    DisplayFramebufferRegistry, DisplayOutputId, DisplayOutputRegistry,
    DisplayPreparedKmsRouteResources, DisplayPreparedResources, DisplayTargetRoute,
    DisplayTransitionIdentity,
};

use super::DisplayPublishedResourcePreflightError as Error;

/// One validated route-to-output binding. It owns no kernel resource.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DisplayPublishedResourceRoute {
    route: DisplayTargetRoute,
    output: DisplayOutputId,
    output_generation: u64,
    presentation_target: KmsPresentationTargetId,
    presentation_target_generation: u64,
    framebuffer: DrmFramebufferId,
}

impl DisplayPublishedResourceRoute {
    pub const fn route(self) -> DisplayTargetRoute {
        self.route
    }
    pub const fn output(self) -> DisplayOutputId {
        self.output
    }
    pub const fn output_generation(self) -> u64 {
        self.output_generation
    }
    pub const fn presentation_target(self) -> KmsPresentationTargetId {
        self.presentation_target
    }
    pub const fn presentation_target_generation(self) -> u64 {
        self.presentation_target_generation
    }
    pub const fn framebuffer(self) -> DrmFramebufferId {
        self.framebuffer
    }
}

/// Immutable result of a successful read-only preflight.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DisplayPublishedResourcePreflight {
    identity: DisplayTransitionIdentity,
    routes: Vec<DisplayPublishedResourceRoute>,
}

impl DisplayPublishedResourcePreflight {
    pub fn validate(
        identity: DisplayTransitionIdentity,
        prepared: &DisplayPreparedResources<DisplayPreparedKmsRouteResources>,
        outputs: &DisplayOutputRegistry,
        framebuffers: &DisplayFramebufferRegistry<KmsOwnedGbmScanoutFramebuffer>,
        routes: &[(DisplayTargetRoute, DisplayOutputId, u64)],
    ) -> Result<Self, Error> {
        if prepared.identity() != identity {
            return Err(Error::WrongDevice);
        }
        if routes.len() != prepared.resources().len() {
            return Err(Error::PreparedRouteCountMismatch);
        }

        let mut seen_routes =
            HashSet::<(aurea_drm::DrmDeviceIdentity, DrmConnectorId)>::with_capacity(routes.len());
        let mut seen_outputs = HashSet::<DisplayOutputId>::with_capacity(routes.len());
        let mut seen_crtcs = HashSet::<DrmCrtcId>::with_capacity(routes.len());
        let mut seen_framebuffers = HashSet::<DrmFramebufferId>::with_capacity(routes.len());
        let mut validated = Vec::with_capacity(routes.len());

        for (route, output_id, generation) in routes {
            if route.device != identity.device() {
                return Err(Error::WrongDevice);
            }
            if !seen_routes.insert((route.device, route.connector)) {
                return Err(Error::DuplicateRoute {
                    connector: route.connector,
                });
            }
            if !seen_outputs.insert(*output_id) {
                return Err(Error::DuplicateOutput(*output_id));
            }
            if !seen_crtcs.insert(route.crtc) {
                return Err(Error::DuplicateCrtc(route.crtc));
            }

            let Some(entry) = prepared
                .resources()
                .iter()
                .find(|entry| entry.route() == *route)
            else {
                let same_connector = prepared.resources().iter().any(|entry| {
                    entry.route().device == route.device
                        && entry.route().connector == route.connector
                });
                return Err(if same_connector {
                    Error::RouteMismatch {
                        connector: route.connector,
                    }
                } else {
                    Error::UnexpectedPreparedRoute {
                        connector: route.connector,
                    }
                });
            };

            let Some(framebuffer) = entry.resource().framebuffer() else {
                return Err(Error::FramebufferAlreadyTransferred {
                    connector: route.connector,
                });
            };
            let framebuffer_id = framebuffer.framebuffer();
            if !seen_framebuffers.insert(framebuffer_id) {
                return Err(Error::DuplicateFramebuffer(framebuffer_id));
            }
            if framebuffers
                .get(identity.device(), framebuffer_id)
                .is_some()
            {
                return Err(Error::FramebufferAlreadyRegistered(framebuffer_id));
            }

            let Some(mode_blob) = entry.resource().mode_blob() else {
                return Err(Error::ModeBlobAlreadyTransferred {
                    connector: route.connector,
                });
            };
            if mode_blob.device_identity() != identity.device() {
                return Err(Error::ModeBlobDeviceMismatch {
                    connector: route.connector,
                });
            }
            if mode_blob.device_generation() != identity.device_generation() {
                return Err(Error::ModeBlobGenerationMismatch {
                    connector: route.connector,
                });
            }

            let output = outputs
                .get(*output_id)
                .ok_or(Error::UnknownOutput(*output_id))?;
            if output.device() != route.device
                || output.connector() != route.connector
                || output.crtc() != route.crtc
                || output.generation() != *generation
            {
                return Err(Error::PublishedOutputMismatch(*output_id));
            }

            validated.push(DisplayPublishedResourceRoute {
                route: *route,
                output: *output_id,
                output_generation: *generation,
                presentation_target: output.presentation_target(),
                presentation_target_generation: output.presentation_target_generation(),
                framebuffer: framebuffer_id,
            });
        }

        // Prove exact set equality, not just equal lengths or connector membership.
        for entry in prepared.resources() {
            if !seen_routes.contains(&(entry.route().device, entry.route().connector)) {
                return Err(Error::MissingPreparedRoute {
                    connector: entry.route().connector,
                });
            }
        }

        validated.sort_by_key(|entry| (entry.route.device, entry.route.connector));
        Ok(Self {
            identity,
            routes: validated,
        })
    }

    pub const fn identity(&self) -> DisplayTransitionIdentity {
        self.identity
    }
    pub fn routes(&self) -> &[DisplayPublishedResourceRoute] {
        &self.routes
    }

    /// Confirms that the prepared bundle is still the exact resource snapshot
    /// validated earlier. Identity alone is insufficient because a bundle can
    /// be partially transferred and restored while retaining the same identity.
    pub(crate) fn matches_prepared(
        &self,
        prepared: &DisplayPreparedResources<DisplayPreparedKmsRouteResources>,
    ) -> bool {
        if prepared.identity() != self.identity || prepared.resources().len() != self.routes.len() {
            return false;
        }
        self.routes.iter().all(|published| {
            prepared.resources().iter().any(|entry| {
                if entry.route() != published.route {
                    return false;
                }
                let Some(framebuffer) = entry.resource().framebuffer() else {
                    return false;
                };
                framebuffer.framebuffer() == published.framebuffer
                    && entry.resource().mode_blob().is_some()
            })
        })
    }
}
