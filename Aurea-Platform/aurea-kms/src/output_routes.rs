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
mod tests {
    use super::*;

    fn mode() -> DrmDisplayMode {
        DrmDisplayMode::new(1920, 1080, 60_000, 148_500, 2200, 1125, 0).unwrap()
    }

    fn route(output: u128, connector: u32, crtc: u32) -> KmsOutputRoute {
        KmsOutputRoute::new(
            output,
            DrmConnectorId::new(connector),
            DrmCrtcId::new(crtc),
            mode(),
        )
    }

    fn clone_route(output: u128, connector: u32, crtc: u32, group: u64) -> KmsOutputRoute {
        KmsOutputRoute::new_in_clone_group(
            output,
            DrmConnectorId::new(connector),
            DrmCrtcId::new(crtc),
            mode(),
            group,
        )
    }

    #[test]
    fn rejects_duplicate_output_connector_and_exclusive_crtc_ownership() {
        let mut routes = KmsOutputRouteRegistry::new();
        routes.insert(route(1, 10, 20)).unwrap();
        assert_eq!(
            routes.insert(route(1, 11, 21)),
            Err(KmsOutputRouteError::OutputAlreadyRouted)
        );
        assert_eq!(
            routes.insert(route(2, 10, 21)),
            Err(KmsOutputRouteError::ConnectorAlreadyAssigned)
        );
        assert_eq!(
            routes.insert(route(2, 11, 20)),
            Err(KmsOutputRouteError::CrtcAlreadyAssigned)
        );
        assert_eq!(routes.len(), 1);
    }

    #[test]
    fn permits_only_explicit_same_mode_clone_group_to_share_crtc() {
        let mut routes = KmsOutputRouteRegistry::new();
        routes.insert(clone_route(1, 10, 20, 7)).unwrap();
        routes.insert(clone_route(2, 11, 20, 7)).unwrap();
        assert_eq!(routes.crtc_owner_count(DrmCrtcId::new(20)), 2);
        assert_eq!(routes.clone_group_member_count(7), 2);
        assert_eq!(
            routes.insert(route(3, 12, 20)),
            Err(KmsOutputRouteError::CrtcAlreadyAssigned)
        );
        assert_eq!(
            routes.insert(clone_route(3, 12, 20, 8)),
            Err(KmsOutputRouteError::CrtcAlreadyAssigned)
        );
    }

    #[test]
    fn clone_group_cannot_split_across_crtcs_or_modes() {
        let mut routes = KmsOutputRouteRegistry::new();
        routes.insert(clone_route(1, 10, 20, 7)).unwrap();
        assert_eq!(
            routes.insert(clone_route(2, 11, 21, 7)),
            Err(KmsOutputRouteError::CloneGroupConflict)
        );
        let other_mode = DrmDisplayMode::new(2560, 1440, 60_000, 241_500, 2720, 1481, 0).unwrap();
        let mismatched = KmsOutputRoute::new_in_clone_group(
            2,
            DrmConnectorId::new(11),
            DrmCrtcId::new(20),
            other_mode,
            7,
        );
        assert_eq!(
            routes.insert(mismatched),
            Err(KmsOutputRouteError::CloneGroupConflict)
        );
    }

    #[test]
    fn removing_one_clone_member_keeps_crtc_reserved_until_last_member() {
        let mut routes = KmsOutputRouteRegistry::new();
        routes.insert(clone_route(1, 10, 20, 7)).unwrap();
        routes.insert(clone_route(2, 11, 20, 7)).unwrap();
        routes.remove(1).unwrap();
        assert_eq!(routes.crtc_owner_count(DrmCrtcId::new(20)), 1);
        assert_eq!(
            routes.insert(route(3, 12, 20)),
            Err(KmsOutputRouteError::CrtcAlreadyAssigned)
        );
        routes.remove(2).unwrap();
        assert!(!routes.crtc_in_use(DrmCrtcId::new(20)));
        routes.insert(route(3, 12, 20)).unwrap();
    }

    #[test]
    fn replaces_mode_route_after_commit_without_releasing_assignment() {
        let mut routes = KmsOutputRouteRegistry::new();
        let initial = route(1, 10, 20);
        routes.insert(initial).unwrap();
        let changed_mode = KmsOutputRoute::new(
            1,
            DrmConnectorId::new(10),
            DrmCrtcId::new(20),
            DrmDisplayMode::new(2560, 1440, 60_000, 241_500, 2720, 1481, 0).unwrap(),
        );
        assert_eq!(routes.replace_after_commit(changed_mode), Ok(initial));
        assert_eq!(routes.get(1).unwrap().mode(), changed_mode.mode());
    }

    #[test]
    fn route_replacement_rejects_conflicts_without_mutating_current_route() {
        let mut routes = KmsOutputRouteRegistry::new();
        let initial = route(1, 10, 20);
        routes.insert(initial).unwrap();
        routes.insert(route(2, 11, 21)).unwrap();
        assert_eq!(
            routes.replace_after_commit(route(1, 11, 22)),
            Err(KmsOutputRouteError::ConnectorAlreadyAssigned)
        );
        assert_eq!(routes.get(1), Some(&initial));
    }

    #[test]
    fn clone_member_cannot_leave_group_while_other_members_remain() {
        let mut routes = KmsOutputRouteRegistry::new();
        routes.insert(clone_route(1, 10, 20, 7)).unwrap();
        routes.insert(clone_route(2, 11, 20, 7)).unwrap();
        assert_eq!(
            routes.replace_after_commit(route(1, 10, 21)),
            Err(KmsOutputRouteError::CloneGroupConflict)
        );
        assert_eq!(routes.get(1).unwrap().clone_group(), Some(7));
    }
}
