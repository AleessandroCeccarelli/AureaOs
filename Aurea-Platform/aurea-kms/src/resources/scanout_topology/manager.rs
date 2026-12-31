// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Pure correlation of one captured DRM scanout state with its resource inventory.

use std::collections::{HashMap, HashSet};

use aurea_drm::{DrmConnectorId, DrmCrtcId, DrmDeviceIdentity, DrmPlaneId, DrmResourceSnapshot};

use super::{DrmObservedScanoutRoute, DrmScanoutTopologyError, DrmUnboundScanoutConnector};
use crate::DrmScanoutStateSnapshot;

/// Complete read-only correlation of connector, CRTC and plane state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DrmScanoutTopologySnapshot {
    device_generation: u64,
    routes: Vec<DrmObservedScanoutRoute>,
    unbound_connectors: Vec<DrmUnboundScanoutConnector>,
}

impl DrmScanoutTopologySnapshot {
    pub const fn device_generation(&self) -> u64 { self.device_generation }
    pub fn routes(&self) -> &[DrmObservedScanoutRoute] { &self.routes }
    pub fn unbound_connectors(&self) -> &[DrmUnboundScanoutConnector] { &self.unbound_connectors }
}

/// Coordinates strict physical scanout correlation without performing KMS mutations.
#[derive(Debug, Default, Clone, Copy)]
pub struct DrmScanoutTopologyManager;

impl DrmScanoutTopologyManager {
    pub fn resolve(
        &self,
        inventory: &DrmResourceSnapshot,
        state: &DrmScanoutStateSnapshot,
        expected_device: DrmDeviceIdentity,
        expected_generation: u64,
    ) -> Result<DrmScanoutTopologySnapshot, DrmScanoutTopologyError> {
        if state.device_identity() != expected_device {
            return Err(DrmScanoutTopologyError::DeviceMismatch);
        }
        if state.device_generation() != expected_generation || expected_generation == 0 {
            return Err(DrmScanoutTopologyError::GenerationMismatch);
        }

        let mut inventory_connectors = HashSet::new();
        for item in inventory.connectors() {
            if !inventory_connectors.insert(item.connector()) {
                return Err(DrmScanoutTopologyError::DuplicateConnector(item.connector()));
            }
        }
        let mut inventory_crtcs = HashSet::new();
        for id in inventory.crtcs() {
            if !inventory_crtcs.insert(*id) {
                return Err(DrmScanoutTopologyError::DuplicateCrtc(*id));
            }
        }
        let mut inventory_planes = HashSet::new();
        for id in inventory.planes() {
            if !inventory_planes.insert(*id) {
                return Err(DrmScanoutTopologyError::DuplicatePlane(*id));
            }
        }

        let mut crtcs = HashMap::new();
        for item in state.crtcs() {
            let id = DrmCrtcId::new(item.object_id);
            if !inventory_crtcs.contains(&id) {
                return Err(DrmScanoutTopologyError::UnexpectedCrtcState(id));
            }
            if crtcs.insert(id, item).is_some() {
                return Err(DrmScanoutTopologyError::DuplicateCrtc(id));
            }
            if item.active > 1 {
                return Err(DrmScanoutTopologyError::InvalidCrtcActiveValue { crtc: id, value: item.active });
            }
            if item.active == 1 && item.mode_blob_id == 0 {
                return Err(DrmScanoutTopologyError::ActiveCrtcWithoutMode { crtc: id });
            }
        }

        for id in &inventory_crtcs { if !crtcs.contains_key(id) { return Err(DrmScanoutTopologyError::MissingCrtcState(*id)); } }

        let mut connector_bindings = Vec::new();
        let mut unbound = Vec::new();
        let mut seen_connectors = HashSet::new();
        for item in state.connectors() {
            let id = DrmConnectorId::new(item.object_id);
            if !inventory_connectors.contains(&id) {
                return Err(DrmScanoutTopologyError::UnexpectedConnectorState(id));
            }
            if !seen_connectors.insert(id) {
                return Err(DrmScanoutTopologyError::DuplicateConnector(id));
            }
            if item.crtc_id == 0 {
                unbound.push(DrmUnboundScanoutConnector { connector: id });
                continue;
            }
            let crtc = DrmCrtcId::new(u32::try_from(item.crtc_id).map_err(|_| DrmScanoutTopologyError::MissingCrtcForConnector { connector: id, crtc: DrmCrtcId::new(u32::MAX) })?);
            let observed = crtcs.get(&crtc).ok_or(DrmScanoutTopologyError::MissingCrtcForConnector { connector: id, crtc })?;
            if observed.active != 1 {
                return Err(DrmScanoutTopologyError::InactiveCrtcForConnector { connector: id, crtc });
            }
            connector_bindings.push((id, crtc, observed.mode_blob_id));
        }

        for id in &inventory_connectors { if !seen_connectors.contains(id) { return Err(DrmScanoutTopologyError::MissingConnectorState(*id)); } }

        let mut active_planes: HashMap<DrmCrtcId, Vec<DrmPlaneId>> = HashMap::new();
        let mut seen_planes = HashSet::new();
        for item in state.planes() {
            let plane = DrmPlaneId::new(item.object_id);
            if !inventory_planes.contains(&plane) {
                return Err(DrmScanoutTopologyError::UnexpectedPlaneState(plane));
            }
            if !seen_planes.insert(plane) {
                return Err(DrmScanoutTopologyError::DuplicatePlane(plane));
            }
            if item.framebuffer_id == 0 && item.crtc_id == 0 { continue; }
            if item.framebuffer_id == 0 || item.crtc_id == 0 {
                return Err(DrmScanoutTopologyError::PartialPlaneBinding { plane });
            }
            let raw_crtc = u32::try_from(item.crtc_id).map_err(|_| DrmScanoutTopologyError::MissingCrtcForPlane { plane, crtc: DrmCrtcId::new(u32::MAX) })?;
            let crtc = DrmCrtcId::new(raw_crtc);
            let observed = crtcs.get(&crtc).ok_or(DrmScanoutTopologyError::MissingCrtcForPlane { plane, crtc })?;
            if observed.active != 1 {
                return Err(DrmScanoutTopologyError::InactiveCrtcForPlane { plane, crtc });
            }
            active_planes.entry(crtc).or_default().push(plane);
        }

        for id in &inventory_planes { if !seen_planes.contains(id) { return Err(DrmScanoutTopologyError::MissingPlaneState(*id)); } }

        let mut routes = Vec::with_capacity(connector_bindings.len());
        for (connector, crtc, mode_blob_id) in connector_bindings {
            let mut planes = active_planes.get(&crtc).cloned().unwrap_or_default();
            planes.sort_unstable();
            routes.push(DrmObservedScanoutRoute { connector, crtc, mode_blob_id, active_plane_ids: planes });
        }
        routes.sort_by_key(|route| route.connector);
        unbound.sort_by_key(|item| item.connector);
        Ok(DrmScanoutTopologySnapshot { device_generation: state.device_generation(), routes, unbound_connectors: unbound })
    }
}
