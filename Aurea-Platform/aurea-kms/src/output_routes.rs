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
    fn releases_route_for_reassignment_after_detach() {
        let mut routes = KmsOutputRouteRegistry::new();
        routes.insert(route(1, 10, 20)).unwrap();
        assert_eq!(routes.remove(1).unwrap().crtc(), DrmCrtcId::new(20));
        routes.insert(route(2, 10, 20)).unwrap();
        assert_eq!(routes.get(2).unwrap().connector(), DrmConnectorId::new(10));
    }
}
