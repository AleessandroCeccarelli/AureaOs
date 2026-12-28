// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! AureaOS-owned connector-to-CRTC assignments for physical outputs.

use std::collections::HashMap;

use aurea_drm::{DrmConnectorId, DrmCrtcId, DrmDisplayMode};

/// Active native route selected for one logical output.
///
/// Clone membership is explicit policy, never inferred from matching modes or
/// hardware compatibility. This value owns no DRM descriptor or scanout resource.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KmsOutputRoute {
    output_id: u128,
    connector: DrmConnectorId,
    crtc: DrmCrtcId,
    mode: DrmDisplayMode,
    clone_group: Option<u64>,
}

impl KmsOutputRoute {
    /// Creates an exclusive route. The CRTC cannot be shared with another route.
    pub const fn new(
        output_id: u128,
        connector: DrmConnectorId,
        crtc: DrmCrtcId,
        mode: DrmDisplayMode,
    ) -> Self {
        Self {
            output_id,
            connector,
            crtc,
            mode,
            clone_group: None,
        }
    }

    /// Creates a route in an explicitly selected clone group.
    ///
    /// Group zero is reserved and rejected by the registry.
    pub const fn new_in_clone_group(
        output_id: u128,
        connector: DrmConnectorId,
        crtc: DrmCrtcId,
        mode: DrmDisplayMode,
        clone_group: u64,
    ) -> Self {
        Self {
            output_id,
            connector,
            crtc,
            mode,
            clone_group: Some(clone_group),
        }
    }

    pub const fn output_id(self) -> u128 {
        self.output_id
    }
    pub const fn connector(self) -> DrmConnectorId {
        self.connector
    }
    pub const fn crtc(self) -> DrmCrtcId {
        self.crtc
    }
    pub const fn mode(self) -> DrmDisplayMode {
        self.mode
    }
    pub const fn clone_group(self) -> Option<u64> {
        self.clone_group
    }
}

/// Errors raised when output routes conflict.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KmsOutputRouteError {
    OutputAlreadyRouted,
    OutputNotRouted,
    ConnectorAlreadyAssigned,
    CrtcAlreadyAssigned,
    InvalidCloneGroup,
    CloneGroupConflict,
}

/// Owns active connector/CRTC assignments for one DRM device.
///
/// A route is published only after its caller has completed the corresponding
/// KMS configuration transaction. Clone groups are derived from route records,
/// avoiding a second mutable ownership table.
#[derive(Debug, Default)]
pub struct KmsOutputRouteRegistry {
    routes: HashMap<u128, KmsOutputRoute>,
}

impl KmsOutputRouteRegistry {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn get(&self, output_id: u128) -> Option<&KmsOutputRoute> {
        self.routes.get(&output_id)
    }
    pub fn iter(&self) -> impl Iterator<Item = (&u128, &KmsOutputRoute)> {
        self.routes.iter()
    }
    pub fn contains_output(&self, output_id: u128) -> bool {
        self.routes.contains_key(&output_id)
    }
    pub fn connector_in_use(&self, connector: DrmConnectorId) -> bool {
        self.routes
            .values()
            .any(|route| route.connector == connector)
    }
    pub fn crtc_in_use(&self, crtc: DrmCrtcId) -> bool {
        self.routes.values().any(|route| route.crtc == crtc)
    }
    pub fn crtc_owner_count(&self, crtc: DrmCrtcId) -> usize {
        self.routes
            .values()
            .filter(|route| route.crtc == crtc)
            .count()
    }
    pub fn clone_group_member_count(&self, clone_group: u64) -> usize {
        self.routes
            .values()
            .filter(|route| route.clone_group == Some(clone_group))
            .count()
    }

    fn validate_candidate(
        &self,
        route: KmsOutputRoute,
        replacing_output: Option<u128>,
    ) -> Result<(), KmsOutputRouteError> {
        if route.clone_group == Some(0) {
            return Err(KmsOutputRouteError::InvalidCloneGroup);
        }

        for current in self
            .routes
            .values()
            .filter(|current| Some(current.output_id) != replacing_output)
        {
            if current.connector == route.connector {
                return Err(KmsOutputRouteError::ConnectorAlreadyAssigned);
            }

            if current.clone_group == route.clone_group
                && route.clone_group.is_some()
                && (current.crtc != route.crtc || current.mode != route.mode)
            {
                return Err(KmsOutputRouteError::CloneGroupConflict);
            }

            if current.crtc == route.crtc {
                let compatible_clone_members = route.clone_group.is_some()
                    && current.clone_group == route.clone_group
                    && current.mode == route.mode;
                if !compatible_clone_members {
                    return Err(KmsOutputRouteError::CrtcAlreadyAssigned);
                }
            }
        }

        Ok(())
    }

    /// Publishes a route after its KMS transaction has succeeded.
    pub fn insert(&mut self, route: KmsOutputRoute) -> Result<(), KmsOutputRouteError> {
        if self.routes.contains_key(&route.output_id) {
            return Err(KmsOutputRouteError::OutputAlreadyRouted);
        }
        self.validate_candidate(route, None)?;
        self.routes.insert(route.output_id, route);
        Ok(())
    }

    /// Replaces an existing route after the corresponding atomic transaction
    /// has succeeded. Remaining clone members retain their CRTC reservation.
    pub fn replace_after_commit(
        &mut self,
        route: KmsOutputRoute,
    ) -> Result<KmsOutputRoute, KmsOutputRouteError> {
        let Some(previous) = self.routes.get(&route.output_id).copied() else {
            return Err(KmsOutputRouteError::OutputNotRouted);
        };
        if let Some(group) = previous.clone_group {
            if route.clone_group != Some(group) && self.clone_group_member_count(group) > 1 {
                return Err(KmsOutputRouteError::CloneGroupConflict);
            }
        }
        self.validate_candidate(route, Some(route.output_id))?;
        self.routes.insert(route.output_id, route);
        Ok(previous)
    }

    /// Removes one route only after its caller has detached that output's
    /// kernel scanout. A shared CRTC remains reserved while any group member
    /// still has a route record.
    pub fn remove(&mut self, output_id: u128) -> Option<KmsOutputRoute> {
        self.routes.remove(&output_id)
    }

    pub fn len(&self) -> usize {
        self.routes.len()
    }
    pub fn is_empty(&self) -> bool {
        self.routes.is_empty()
    }
}

#[cfg(test)]
#[path = "../tests/unit/output_routes_tests.rs"]
mod tests;
