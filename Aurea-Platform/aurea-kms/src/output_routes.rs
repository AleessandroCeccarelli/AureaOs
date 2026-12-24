// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! AureaOS-owned connector-to-CRTC assignments for physical outputs.

use std::collections::HashMap;

use aurea_drm::{DrmConnectorId, DrmCrtcId, DrmDisplayMode};

/// Active native route selected for one logical output.
///
/// This is configuration state only: it owns no DRM descriptor, kernel
/// handle, framebuffer, event source or scanout resource.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KmsOutputRoute {
    output_id: u128,
    connector: DrmConnectorId,
    crtc: DrmCrtcId,
    mode: DrmDisplayMode,
}

impl KmsOutputRoute {
    pub const fn new(output_id: u128, connector: DrmConnectorId, crtc: DrmCrtcId, mode: DrmDisplayMode) -> Self {
        Self { output_id, connector, crtc, mode }
    }
    pub const fn output_id(self) -> u128 { self.output_id }
    pub const fn connector(self) -> DrmConnectorId { self.connector }
    pub const fn crtc(self) -> DrmCrtcId { self.crtc }
    pub const fn mode(self) -> DrmDisplayMode { self.mode }
}

/// Errors raised when output routes conflict.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KmsOutputRouteError {
    OutputAlreadyRouted,
    OutputNotRouted,
    ConnectorAlreadyAssigned,
    CrtcAlreadyAssigned,
}

/// Owns active connector/CRTC assignments for one DRM device.
///
/// A route is published only after its caller has completed the corresponding
/// KMS configuration transaction. This registry issues no ioctls and does not
/// infer that a requested route is already active in the kernel.
#[derive(Debug, Default)]
pub struct KmsOutputRouteRegistry {
    routes: HashMap<u128, KmsOutputRoute>,
}

impl KmsOutputRouteRegistry {
    pub fn new() -> Self { Self::default() }
    pub fn get(&self, output_id: u128) -> Option<&KmsOutputRoute> { self.routes.get(&output_id) }
    pub fn iter(&self) -> impl Iterator<Item = (&u128, &KmsOutputRoute)> { self.routes.iter() }
    pub fn contains_output(&self, output_id: u128) -> bool { self.routes.contains_key(&output_id) }
    pub fn connector_in_use(&self, connector: DrmConnectorId) -> bool {
        self.routes.values().any(|route| route.connector == connector)
    }
    pub fn crtc_in_use(&self, crtc: DrmCrtcId) -> bool {
        self.routes.values().any(|route| route.crtc == crtc)
    }
    /// Publishes a route after its KMS transaction has succeeded.
    pub fn insert(&mut self, route: KmsOutputRoute) -> Result<(), KmsOutputRouteError> {
        if self.routes.contains_key(&route.output_id) { return Err(KmsOutputRouteError::OutputAlreadyRouted); }
        if self.connector_in_use(route.connector) { return Err(KmsOutputRouteError::ConnectorAlreadyAssigned); }
        if self.crtc_in_use(route.crtc) { return Err(KmsOutputRouteError::CrtcAlreadyAssigned); }
        self.routes.insert(route.output_id, route);
        Ok(())
    }
    /// Replaces an existing route after the corresponding atomic transaction
    /// has succeeded. Conflict checks exclude the route being replaced, so a
    /// mode-only change can retain its connector and CRTC assignment.
    pub fn replace_after_commit(&mut self, route: KmsOutputRoute) -> Result<KmsOutputRoute, KmsOutputRouteError> {
        let Some(previous) = self.routes.get(&route.output_id).copied() else {
            return Err(KmsOutputRouteError::OutputNotRouted);
        };
        if self.routes.values().any(|current| current.output_id != route.output_id && current.connector == route.connector) {
            return Err(KmsOutputRouteError::ConnectorAlreadyAssigned);
        }
        if self.routes.values().any(|current| current.output_id != route.output_id && current.crtc == route.crtc) {
            return Err(KmsOutputRouteError::CrtcAlreadyAssigned);
        }
        self.routes.insert(route.output_id, route);
        Ok(previous)
    }

    /// Removes a route only after the caller has detached its kernel scanout.
    pub fn remove(&mut self, output_id: u128) -> Option<KmsOutputRoute> { self.routes.remove(&output_id) }
    pub fn len(&self) -> usize { self.routes.len() }
    pub fn is_empty(&self) -> bool { self.routes.is_empty() }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn route(output: u128, connector: u32, crtc: u32) -> KmsOutputRoute {
        KmsOutputRoute::new(output, DrmConnectorId::new(connector), DrmCrtcId::new(crtc),
            DrmDisplayMode::new(1920, 1080, 60_000, 148_500, 2200, 1125, 0).unwrap())
    }
    #[test]
    fn rejects_duplicate_output_connector_and_crtc_ownership() {
        let mut routes = KmsOutputRouteRegistry::new();
        routes.insert(route(1, 10, 20)).unwrap();
        assert_eq!(routes.insert(route(1, 11, 21)), Err(KmsOutputRouteError::OutputAlreadyRouted));
        assert_eq!(routes.insert(route(2, 10, 21)), Err(KmsOutputRouteError::ConnectorAlreadyAssigned));
        assert_eq!(routes.insert(route(2, 11, 20)), Err(KmsOutputRouteError::CrtcAlreadyAssigned));
        assert_eq!(routes.len(), 1);
    }
    #[test]
    fn replaces_mode_route_after_commit_without_releasing_its_assignment() {
        let mut routes = KmsOutputRouteRegistry::new();
        let initial = route(1, 10, 20);
        routes.insert(initial).unwrap();
        let changed_mode = KmsOutputRoute::new(1, DrmConnectorId::new(10), DrmCrtcId::new(20),
            DrmDisplayMode::new(2560, 1440, 60_000, 241_500, 2720, 1481, 0).unwrap());
        assert_eq!(routes.replace_after_commit(changed_mode), Ok(initial));
        assert_eq!(routes.get(1).unwrap().mode(), changed_mode.mode());
        assert_eq!(routes.len(), 1);
    }

    #[test]
    fn route_replacement_rejects_conflicts_without_mutating_current_route() {
        let mut routes = KmsOutputRouteRegistry::new();
        let initial = route(1, 10, 20);
        routes.insert(initial).unwrap();
        routes.insert(route(2, 11, 21)).unwrap();
        let conflicting = route(1, 11, 22);
        assert_eq!(routes.replace_after_commit(conflicting), Err(KmsOutputRouteError::ConnectorAlreadyAssigned));
        assert_eq!(routes.get(1), Some(&initial));
    }

    #[test]
    fn releases_route_for_reassignment_after_detach() {
        let mut routes = KmsOutputRouteRegistry::new();
        routes.insert(route(1, 10, 20)).unwrap();
        assert_eq!(routes.remove(1).unwrap().crtc(), DrmCrtcId::new(20));
        routes.insert(route(2, 10, 20)).unwrap();
        assert_eq!(routes.get(2).unwrap().connector(), DrmConnectorId::new(10));
    }
}
