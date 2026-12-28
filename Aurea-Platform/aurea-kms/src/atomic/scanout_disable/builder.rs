// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Canonical physical CRTC detach write-set preparation.

use std::collections::HashSet;

use aurea_drm::{DrmCrtcId, DrmPlaneId};

use crate::{DrmPropertyDescriptor, DrmScanoutStateSnapshot};

use super::super::properties::{KmsAtomicPropertyError, resolve_atomic_property};
use super::super::request::{property_handle_from_id, property_write};
use super::super::validation::{KmsCrtcStateBinding, KmsPlaneStateBinding};
use super::errors::KmsScanoutDisableBuildError;
use super::types::{KmsScanoutDisableObjects, KmsScanoutDisablePlan};

fn property_id(
    object_id: u32,
    properties: &[DrmPropertyDescriptor],
    name: &'static str,
) -> Result<drm::control::property::Handle, KmsScanoutDisableBuildError> {
    let id = resolve_atomic_property(object_id, properties, name).map_err(|error| match error {
        KmsAtomicPropertyError::Missing { .. } => KmsScanoutDisableBuildError::MissingProperty {
            object_id,
            name: name.to_owned(),
        },
        other => KmsScanoutDisableBuildError::Property(other.to_string()),
    })?;
    property_handle_from_id(id).ok_or_else(|| KmsScanoutDisableBuildError::InvalidPropertyHandle {
        object_id,
        name: name.to_owned(),
    })
}

/// Builds the complete detach write set for one active physical CRTC.
///
/// The supplied typed connector/plane handles must enumerate every connector
/// and plane currently bound to the target CRTC in the same snapshot. The
/// function checks exact object IDs and rejects omitted or unrelated objects.
/// It resolves only mutable atomic properties from the captured catalogs.
pub fn build_scanout_disable_plan(
    snapshot: &DrmScanoutStateSnapshot,
    objects: KmsScanoutDisableObjects<'_>,
) -> Result<KmsScanoutDisablePlan, KmsScanoutDisableBuildError> {
    let crtc_id = u32::from(objects.crtc);
    if crtc_id == 0 {
        return Err(KmsScanoutDisableBuildError::ZeroObjectId("CRTC"));
    }
    let mut all_crtc_ids = HashSet::with_capacity(snapshot.crtcs.len());
    for state in &snapshot.crtcs {
        if state.object_id == 0 {
            return Err(KmsScanoutDisableBuildError::ZeroObjectId(
                "CRTC snapshot object",
            ));
        }
        if !all_crtc_ids.insert(state.object_id) {
            return Err(KmsScanoutDisableBuildError::DuplicateCrtc(state.object_id));
        }
    }
    let mut matching_crtcs = snapshot
        .crtcs
        .iter()
        .filter(|state| state.object_id == crtc_id);
    let crtc_state = matching_crtcs
        .next()
        .ok_or(KmsScanoutDisableBuildError::MissingCrtc(crtc_id))?;
    if matching_crtcs.next().is_some() {
        return Err(KmsScanoutDisableBuildError::DuplicateCrtc(crtc_id));
    }
    if crtc_state.active > 1 {
        return Err(KmsScanoutDisableBuildError::InvalidCrtcActiveValue {
            crtc_id,
            value: crtc_state.active,
        });
    }
    if crtc_state.active == 1 && crtc_state.mode_blob_id == 0 {
        return Err(KmsScanoutDisableBuildError::ActiveCrtcWithoutMode(crtc_id));
    }

    let mut connector_ids = HashSet::with_capacity(snapshot.connectors.len());
    for state in &snapshot.connectors {
        if state.object_id == 0 {
            return Err(KmsScanoutDisableBuildError::ZeroObjectId("connector"));
        }
        if !connector_ids.insert(state.object_id) {
            return Err(KmsScanoutDisableBuildError::DuplicateConnectorState(
                state.object_id,
            ));
        }
    }
    let known_crtcs: HashSet<u64> = snapshot
        .crtcs
        .iter()
        .map(|state| u64::from(state.object_id))
        .collect();
    for state in &snapshot.connectors {
        if state.crtc_id != 0 && !known_crtcs.contains(&state.crtc_id) {
            return Err(KmsScanoutDisableBuildError::DanglingConnectorCrtc {
                connector_id: state.object_id,
                crtc_id: state.crtc_id,
            });
        }
    }
    let mut plane_ids = HashSet::with_capacity(snapshot.planes.len());
    for state in &snapshot.planes {
        if state.object_id == 0 {
            return Err(KmsScanoutDisableBuildError::ZeroObjectId("plane"));
        }
        if !plane_ids.insert(state.object_id) {
            return Err(KmsScanoutDisableBuildError::DuplicatePlaneState(
                state.object_id,
            ));
        }
    }

    for state in &snapshot.planes {
        if state.crtc_id != 0 && !known_crtcs.contains(&state.crtc_id) {
            return Err(KmsScanoutDisableBuildError::DanglingPlaneCrtc {
                plane_id: state.object_id,
                crtc_id: state.crtc_id,
            });
        }
    }

    let expected_connectors: HashSet<u32> = snapshot
        .connectors
        .iter()
        .filter(|state| state.crtc_id == u64::from(crtc_id))
        .map(|state| state.object_id)
        .collect();
    let mut supplied_connectors = HashSet::with_capacity(objects.connectors.len());
    for handle in objects.connectors {
        let id = u32::from(*handle);
        if id == 0 {
            return Err(KmsScanoutDisableBuildError::ZeroObjectId(
                "connector handle",
            ));
        }
        if !supplied_connectors.insert(id) {
            return Err(KmsScanoutDisableBuildError::DuplicateConnectorHandle(id));
        }
        if !expected_connectors.contains(&id) {
            return Err(KmsScanoutDisableBuildError::UnexpectedConnectorHandle(id));
        }
    }
    if let Some(id) = expected_connectors.difference(&supplied_connectors).next() {
        return Err(KmsScanoutDisableBuildError::MissingConnectorHandle(*id));
    }

    let expected_planes: HashSet<u32> = snapshot
        .planes
        .iter()
        .filter(|state| state.crtc_id == u64::from(crtc_id))
        .map(|state| state.object_id)
        .collect();
    let mut supplied_planes = HashSet::with_capacity(objects.planes.len());
    for handle in objects.planes {
        let id = u32::from(*handle);
        if id == 0 {
            return Err(KmsScanoutDisableBuildError::ZeroObjectId("plane handle"));
        }
        if !supplied_planes.insert(id) {
            return Err(KmsScanoutDisableBuildError::DuplicatePlaneHandle(id));
        }
        if !expected_planes.contains(&id) {
            return Err(KmsScanoutDisableBuildError::UnexpectedPlaneHandle(id));
        }
    }
    if let Some(id) = expected_planes.difference(&supplied_planes).next() {
        return Err(KmsScanoutDisableBuildError::MissingPlaneHandle(*id));
    }

    let crtc_mode = property_id(crtc_id, &crtc_state.properties, "MODE_ID")?;
    let crtc_active = property_id(crtc_id, &crtc_state.properties, "ACTIVE")?;
    let mut writes = Vec::with_capacity(objects.connectors.len() + objects.planes.len() * 2 + 2);

    for handle in objects.connectors {
        let id = u32::from(*handle);
        let state = snapshot
            .connectors
            .iter()
            .find(|state| state.object_id == id)
            .ok_or(KmsScanoutDisableBuildError::MissingConnectorHandle(id))?;
        let binding = property_id(id, &state.properties, "CRTC_ID")?;
        writes.push(property_write(*handle, binding, 0_u64));
    }

    let mut plane_bindings = Vec::with_capacity(objects.planes.len());
    for handle in objects.planes {
        let id = u32::from(*handle);
        let state = snapshot
            .planes
            .iter()
            .find(|state| state.object_id == id)
            .ok_or(KmsScanoutDisableBuildError::MissingPlaneHandle(id))?;
        let framebuffer = property_id(id, &state.properties, "FB_ID")?;
        let plane_crtc = property_id(id, &state.properties, "CRTC_ID")?;
        writes.push(property_write(*handle, framebuffer, 0_u64));
        writes.push(property_write(*handle, plane_crtc, 0_u64));
        plane_bindings.push(KmsPlaneStateBinding {
            plane: DrmPlaneId::new(id),
            framebuffer_property: framebuffer,
            crtc_property: plane_crtc,
            previous_framebuffer: state.framebuffer_id,
            previous_crtc: state.crtc_id,
        });
    }

    writes.push(property_write(objects.crtc, crtc_mode, 0_u64));
    writes.push(property_write(objects.crtc, crtc_active, 0_u64));

    Ok(KmsScanoutDisablePlan {
        device_identity: snapshot.device_identity,
        device_generation: snapshot.device_generation,
        writes,
        crtc_binding: KmsCrtcStateBinding {
            crtc: DrmCrtcId::new(crtc_id),
            mode_id_property: crtc_mode,
            active_property: crtc_active,
            previous_mode_blob: crtc_state.mode_blob_id,
            previous_active: crtc_state.active,
        },
        plane_bindings,
    })
}
