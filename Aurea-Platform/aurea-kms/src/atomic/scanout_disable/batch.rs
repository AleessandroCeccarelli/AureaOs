// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Multi-CRTC scanout-disable plan construction.

use std::collections::HashSet;

use aurea_drm::{DrmCrtcId, DrmDeviceIdentity};
use drm::control::{connector, crtc, plane, property::Handle as PropertyHandle};

use crate::{
    DrmAtomicPropertyWrite, DrmScanoutStateSnapshot, KmsCrtcStateBinding, KmsPlaneStateBinding,
    merge_atomic_property_writes, property_handle_from_id, resolve_atomic_property,
};

use super::{KmsScanoutDisableBuildError, KmsScanoutDisableObjects, build_scanout_disable_plan};

/// One device-wide physical scanout-disable write set.
///
/// Every CRTC is represented exactly once. Connector and plane writes are
/// collected from the same physical snapshot and merged into one canonical
/// request; this type is preparation only and carries no kernel completion.
#[derive(Debug, Clone)]
pub struct KmsScanoutDisableBatchPlan {
    device_identity: DrmDeviceIdentity,
    device_generation: u64,
    writes: Vec<DrmAtomicPropertyWrite>,
    crtc_bindings: Vec<KmsCrtcStateBinding>,
    connector_bindings: Vec<KmsConnectorStateBinding>,
    plane_bindings: Vec<KmsPlaneStateBinding>,
}

/// Prior connector-to-CRTC state bound to the exact connector property.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KmsConnectorStateBinding {
    pub connector_id: u32,
    pub crtc_property: PropertyHandle,
    pub previous_crtc: u64,
}

impl KmsScanoutDisableBatchPlan {
    pub const fn device_identity(&self) -> DrmDeviceIdentity {
        self.device_identity
    }

    pub const fn device_generation(&self) -> u64 {
        self.device_generation
    }

    pub fn writes(&self) -> &[DrmAtomicPropertyWrite] {
        &self.writes
    }

    pub fn crtc_bindings(&self) -> &[KmsCrtcStateBinding] {
        &self.crtc_bindings
    }

    pub fn connector_bindings(&self) -> &[KmsConnectorStateBinding] {
        &self.connector_bindings
    }

    pub fn plane_bindings(&self) -> &[KmsPlaneStateBinding] {
        &self.plane_bindings
    }
}

/// Builds one canonical disable plan for a set of physical CRTCs.
///
/// All entries must come from the same DRM snapshot. Duplicate CRTCs are
/// rejected before any plan is returned, and the final property set is merged
/// and conflict-checked before it can be validated or submitted.
pub fn build_scanout_disable_batch_plan(
    snapshot: &DrmScanoutStateSnapshot,
    objects: &[KmsScanoutDisableObjects<'_>],
) -> Result<KmsScanoutDisableBatchPlan, KmsScanoutDisableBuildError> {
    if objects.is_empty() {
        return Err(KmsScanoutDisableBuildError::ZeroObjectId("CRTC batch"));
    }

    let mut seen_crtcs = HashSet::with_capacity(objects.len());
    let mut writes_by_crtc = Vec::with_capacity(objects.len());
    let mut crtc_bindings = Vec::with_capacity(objects.len());
    let mut plane_bindings = Vec::new();
    let mut connector_bindings = Vec::new();
    let mut seen_connectors = HashSet::new();

    for entry in objects {
        let crtc_id = u32::from(entry.crtc);
        if !seen_crtcs.insert(crtc_id) {
            return Err(KmsScanoutDisableBuildError::DuplicateCrtc(crtc_id));
        }

        let plan = build_scanout_disable_plan(snapshot, *entry)?;
        writes_by_crtc.push(plan.writes().to_vec());
        crtc_bindings.push(plan.crtc_binding());
        for handle in entry.connectors {
            let connector_id = u32::from(*handle);
            if !seen_connectors.insert(connector_id) {
                return Err(KmsScanoutDisableBuildError::DuplicateConnectorHandle(
                    connector_id,
                ));
            }
            let state = snapshot
                .connectors()
                .iter()
                .find(|state| state.object_id == connector_id)
                .ok_or(KmsScanoutDisableBuildError::MissingConnectorHandle(
                    connector_id,
                ))?;
            let property_id =
                resolve_atomic_property(connector_id, &state.properties, "CRTC_ID")
                    .map_err(|error| KmsScanoutDisableBuildError::Property(error.to_string()))?;
            let crtc_property = property_handle_from_id(property_id).ok_or_else(|| {
                KmsScanoutDisableBuildError::InvalidPropertyHandle {
                    object_id: connector_id,
                    name: "CRTC_ID".to_owned(),
                }
            })?;
            connector_bindings.push(KmsConnectorStateBinding {
                connector_id,
                crtc_property,
                previous_crtc: state.crtc_id,
            });
        }
        for binding in plan.plane_bindings() {
            if plane_bindings
                .iter()
                .any(|existing: &KmsPlaneStateBinding| existing.plane == binding.plane)
            {
                return Err(KmsScanoutDisableBuildError::DuplicatePlaneHandle(
                    binding.plane.raw(),
                ));
            }
            plane_bindings.push(*binding);
        }
    }

    crtc_bindings.sort_by_key(|binding| binding.crtc.raw());
    connector_bindings.sort_by_key(|binding| binding.connector_id);
    plane_bindings.sort_by_key(|binding| binding.plane.raw());

    let merged = merge_atomic_property_writes(&writes_by_crtc)
        .map_err(|error| KmsScanoutDisableBuildError::Property(error.to_string()))?;

    Ok(KmsScanoutDisableBatchPlan {
        device_identity: snapshot.device_identity,
        device_generation: snapshot.device_generation,
        writes: merged,
        crtc_bindings,
        connector_bindings,
        plane_bindings,
    })
}

/// Derives complete connector and plane handle sets from one physical snapshot
/// for the requested CRTCs, then builds the canonical disable batch.
///
/// This is the preferred path for lifecycle teardown: callers select CRTCs from
/// published Display output identities, while KMS derives every currently bound
/// connector and plane from the same descriptor-scoped snapshot. No plane
/// assignment is guessed from logical output metadata.
pub fn build_scanout_disable_batch_plan_for_crtcs(
    snapshot: &DrmScanoutStateSnapshot,
    crtcs: &[DrmCrtcId],
) -> Result<KmsScanoutDisableBatchPlan, KmsScanoutDisableBuildError> {
    if crtcs.is_empty() {
        return Err(KmsScanoutDisableBuildError::ZeroObjectId("CRTC batch"));
    }

    let mut entries = Vec::with_capacity(crtcs.len());
    let mut connector_sets = Vec::with_capacity(crtcs.len());
    let mut plane_sets = Vec::with_capacity(crtcs.len());
    for crtc_id in crtcs {
        let raw = crtc_id.raw();
        let connectors = snapshot
            .connectors()
            .iter()
            .filter(|state| state.crtc_id == u64::from(raw))
            .map(|state| connector::Handle::from(state.object_id))
            .collect::<Vec<_>>();
        let planes = snapshot
            .planes()
            .iter()
            .filter(|state| state.crtc_id == u64::from(raw))
            .map(|state| plane::Handle::from(state.object_id))
            .collect::<Vec<_>>();
        connector_sets.push(connectors);
        plane_sets.push(planes);
    }
    for (index, crtc_id) in crtcs.iter().enumerate() {
        entries.push(KmsScanoutDisableObjects {
            crtc: crtc::Handle::from(crtc_id.raw()),
            connectors: &connector_sets[index],
            planes: &plane_sets[index],
        });
    }
    build_scanout_disable_batch_plan(snapshot, &entries)
}

/// Returns the physical CRTC IDs represented by this exact plan.
pub fn scanout_disable_batch_crtcs(plan: &KmsScanoutDisableBatchPlan) -> Vec<DrmCrtcId> {
    plan.crtc_bindings
        .iter()
        .map(|binding| binding.crtc)
        .collect()
}
