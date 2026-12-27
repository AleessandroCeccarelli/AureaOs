// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Canonical atomic detach writes for one physical CRTC scanout target.

use std::collections::HashSet;

use aurea_drm::{DrmCrtcId, DrmPlaneId};
use drm::control::{connector, crtc, plane, Device as ControlDevice};

use crate::{DrmPropertyDescriptor, DrmScanoutStateSnapshot};

use super::properties::{KmsAtomicPropertyError, resolve_atomic_property};
use super::request::build_atomic_request;
use super::request::{DrmAtomicPropertyWrite, property_handle_from_id, property_write};
use super::validation::{
    KmsCrtcStateBinding, KmsCrtcStateChangeError, KmsPlaneStateBinding,
    KmsPlaneStateChangeError, ValidatedAtomicRequest, validate_atomic_request,
};

/// Typed connector and plane handles which the caller claims belong to a CRTC.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KmsScanoutDisableObjects<'a> {
    pub crtc: crtc::Handle,
    pub connectors: &'a [connector::Handle],
    pub planes: &'a [plane::Handle],
}

/// A fully identity-checked disable write set and prior-state bindings.
///
/// This is preparation only. It has not passed TEST_ONLY and has not been
/// submitted. The caller must retain the descriptor incarnation and generation
/// authority associated with the snapshot.
#[derive(Debug, Clone)]
pub struct KmsScanoutDisablePlan {
    writes: Vec<DrmAtomicPropertyWrite>,
    crtc_binding: KmsCrtcStateBinding,
    plane_bindings: Vec<KmsPlaneStateBinding>,
}


/// A disable request that passed TEST_ONLY and is restricted to the
/// dedicated blocking scanout-disable submission path.
#[derive(Debug)]
pub struct ValidatedScanoutDisableRequest {
    request: ValidatedAtomicRequest,
    crtc_id: DrmCrtcId,
}

impl ValidatedScanoutDisableRequest {
    /// Physical CRTC whose scanout disable passed TEST_ONLY.
    pub const fn crtc(&self) -> DrmCrtcId { self.crtc_id }

    /// Canonical writes retained from the exact TEST_ONLY request.
    pub fn writes(&self) -> &[DrmAtomicPropertyWrite] {
        self.request.canonical_request().writes()
    }

    pub(super) fn validated_request(&self) -> &ValidatedAtomicRequest {
        &self.request
    }
}

impl KmsScanoutDisablePlan {
    /// Returns the immutable canonical writes prepared from the DRM snapshot.
    pub fn writes(&self) -> &[DrmAtomicPropertyWrite] { &self.writes }

    /// Returns the prior CRTC state used to validate the disable transition.
    pub const fn crtc_binding(&self) -> KmsCrtcStateBinding { self.crtc_binding }

    /// Returns prior plane bindings used to validate the disable transition.
    pub fn plane_bindings(&self) -> &[KmsPlaneStateBinding] { &self.plane_bindings }
}

/// Failure while converting a prepared disable plan into a TEST_ONLY-validated request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KmsScanoutDisableValidationError {
    RequestBuild(crate::DrmAtomicBuildError),
    KernelTestOnly(String),
    CrtcState(KmsCrtcStateChangeError),
    PlaneState(KmsPlaneStateChangeError),
    NonZeroCrtcTarget { crtc_id: u32 },
    NonZeroPlaneTarget { plane_id: u32 },
}

impl std::fmt::Display for KmsScanoutDisableValidationError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::RequestBuild(error) => write!(f, "scanout disable request construction failed: {error}"),
            Self::KernelTestOnly(error) => write!(f, "DRM TEST_ONLY rejected scanout disable: {error}"),
            Self::CrtcState(error) => write!(f, "scanout disable CRTC state validation failed: {error:?}"),
            Self::PlaneState(error) => write!(f, "scanout disable plane state validation failed: {error:?}"),
            Self::NonZeroCrtcTarget { crtc_id } => write!(f, "scanout disable request leaves CRTC {crtc_id} active"),
            Self::NonZeroPlaneTarget { plane_id } => write!(f, "scanout disable request leaves plane {plane_id} attached"),
        }
    }
}
impl std::error::Error for KmsScanoutDisableValidationError {}

/// Builds and TEST_ONLY-validates the exact immutable write set in a disable plan.
/// This does not submit a real commit and does not prove that scanout changed.
pub fn validate_scanout_disable_plan<D: ControlDevice>(
    device: &D,
    plan: &KmsScanoutDisablePlan,
) -> Result<ValidatedScanoutDisableRequest, KmsScanoutDisableValidationError> {
    let request = build_atomic_request(&plan.writes)
        .map_err(KmsScanoutDisableValidationError::RequestBuild)?;
    let validated = validate_atomic_request(device, &request, true)
        .map_err(KmsScanoutDisableValidationError::KernelTestOnly)?;

    let crtc_changes = validated.changed_crtc_states(&[plan.crtc_binding])
        .map_err(KmsScanoutDisableValidationError::CrtcState)?;
    if crtc_changes.iter().any(|change| change.target_active != 0 || change.target_mode_blob != 0) {
        return Err(KmsScanoutDisableValidationError::NonZeroCrtcTarget {
            crtc_id: plan.crtc_binding.crtc.raw(),
        });
    }

    let plane_changes = validated.changed_plane_states(&plan.plane_bindings)
        .map_err(KmsScanoutDisableValidationError::PlaneState)?;
    if let Some(change) = plane_changes.iter().find(|change| {
        change.target_framebuffer != 0 || change.target_crtc != 0
    }) {
        return Err(KmsScanoutDisableValidationError::NonZeroPlaneTarget {
            plane_id: change.plane.raw(),
        });
    }
    Ok(ValidatedScanoutDisableRequest {
        request: validated,
        crtc_id: plan.crtc_binding.crtc,
    })
}

/// Why a physical scanout disable write set could not be prepared.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KmsScanoutDisableBuildError {
    ZeroObjectId(&'static str),
    MissingCrtc(u32),
    DuplicateCrtc(u32),
    DuplicateConnectorState(u32),
    DuplicatePlaneState(u32),
    InvalidCrtcActiveValue { crtc_id: u32, value: u64 },
    ActiveCrtcWithoutMode(u32),
    DanglingConnectorCrtc { connector_id: u32, crtc_id: u64 },
    DanglingPlaneCrtc { plane_id: u32, crtc_id: u64 },
    MissingConnectorHandle(u32),
    UnexpectedConnectorHandle(u32),
    DuplicateConnectorHandle(u32),
    MissingPlaneHandle(u32),
    UnexpectedPlaneHandle(u32),
    DuplicatePlaneHandle(u32),
    MissingProperty { object_id: u32, name: String },
    InvalidPropertyHandle { object_id: u32, name: String },
    Property(String),
    IncompleteConnectorInventory(u32),
    IncompletePlaneInventory(u32),
}

impl std::fmt::Display for KmsScanoutDisableBuildError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::ZeroObjectId(kind) => write!(f, "DRM {kind} has a zero object ID"),
            Self::MissingCrtc(id) => write!(f, "DRM CRTC {id} is absent from the scanout snapshot"),
            Self::DuplicateCrtc(id) => write!(f, "DRM CRTC {id} appears more than once in the scanout snapshot"),
            Self::DuplicateConnectorState(id) => write!(f, "DRM connector {id} appears more than once in the scanout snapshot"),
            Self::DuplicatePlaneState(id) => write!(f, "DRM plane {id} appears more than once in the scanout snapshot"),
            Self::InvalidCrtcActiveValue { crtc_id, value } => write!(f, "DRM CRTC {crtc_id} exposes invalid ACTIVE value {value}"),
            Self::ActiveCrtcWithoutMode(id) => write!(f, "active DRM CRTC {id} has no mode blob"),
            Self::DanglingConnectorCrtc { connector_id, crtc_id } => write!(f, "DRM connector {connector_id} references unknown CRTC {crtc_id}"),
            Self::DanglingPlaneCrtc { plane_id, crtc_id } => write!(f, "DRM plane {plane_id} references unknown CRTC {crtc_id}"),
            Self::MissingConnectorHandle(id) => write!(f, "active connector {id} has no matching typed handle"),
            Self::UnexpectedConnectorHandle(id) => write!(f, "connector handle {id} is not bound to the target CRTC"),
            Self::DuplicateConnectorHandle(id) => write!(f, "connector handle {id} was supplied more than once"),
            Self::MissingPlaneHandle(id) => write!(f, "active plane {id} has no matching typed handle"),
            Self::UnexpectedPlaneHandle(id) => write!(f, "plane handle {id} is not bound to the target CRTC"),
            Self::DuplicatePlaneHandle(id) => write!(f, "plane handle {id} was supplied more than once"),
            Self::MissingProperty { object_id, name } => write!(f, "DRM object {object_id} has no {name} property"),
            Self::InvalidPropertyHandle { object_id, name } => write!(f, "DRM object {object_id} has invalid {name} property ID"),
            Self::Property(message) => write!(f, "DRM atomic property resolution failed: {message}"),
            Self::IncompleteConnectorInventory(id) => write!(f, "connector handle set is incomplete for CRTC {id}"),
            Self::IncompletePlaneInventory(id) => write!(f, "plane handle set is incomplete for CRTC {id}"),
        }
    }
}
impl std::error::Error for KmsScanoutDisableBuildError {}

fn property_id(
    object_id: u32,
    properties: &[DrmPropertyDescriptor],
    name: &'static str,
) -> Result<drm::control::property::Handle, KmsScanoutDisableBuildError> {
    let id = resolve_atomic_property(object_id, properties, name)
        .map_err(|error| match error {
            KmsAtomicPropertyError::Missing { .. } => KmsScanoutDisableBuildError::MissingProperty {
                object_id,
                name: name.to_owned(),
            },
            other => KmsScanoutDisableBuildError::Property(other.to_string()),
        })?;
    property_handle_from_id(id)
        .ok_or_else(|| KmsScanoutDisableBuildError::InvalidPropertyHandle {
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
            return Err(KmsScanoutDisableBuildError::ZeroObjectId("CRTC snapshot object"));
        }
        if !all_crtc_ids.insert(state.object_id) {
            return Err(KmsScanoutDisableBuildError::DuplicateCrtc(state.object_id));
        }
    }
    let mut matching_crtcs = snapshot.crtcs.iter().filter(|state| state.object_id == crtc_id);
    let crtc_state = matching_crtcs.next().ok_or(KmsScanoutDisableBuildError::MissingCrtc(crtc_id))?;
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
            return Err(KmsScanoutDisableBuildError::DuplicateConnectorState(state.object_id));
        }
    }
    let known_crtcs: HashSet<u64> = snapshot.crtcs.iter().map(|state| u64::from(state.object_id)).collect();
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
            return Err(KmsScanoutDisableBuildError::DuplicatePlaneState(state.object_id));
        }
    }

    for state in &snapshot.planes {
        if state.crtc_id != 0 && !known_crtcs.contains(&(state.crtc_id as u32)) {
            return Err(KmsScanoutDisableBuildError::DanglingPlaneCrtc {
                plane_id: state.object_id,
                crtc_id: state.crtc_id,
            });
        }
    }

    let expected_connectors: HashSet<u32> = snapshot.connectors.iter()
        .filter(|state| state.crtc_id == u64::from(crtc_id))
        .map(|state| state.object_id)
        .collect();
    let mut supplied_connectors = HashSet::with_capacity(objects.connectors.len());
    for handle in objects.connectors {
        let id = u32::from(*handle);
        if id == 0 {
            return Err(KmsScanoutDisableBuildError::ZeroObjectId("connector handle"));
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

    let expected_planes: HashSet<u32> = snapshot.planes.iter()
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
        let state = snapshot.connectors.iter().find(|state| state.object_id == id)
            .ok_or(KmsScanoutDisableBuildError::MissingConnectorHandle(id))?;
        let binding = property_id(id, &state.properties, "CRTC_ID")?;
        writes.push(property_write(*handle, binding, 0_u64));
    }

    let mut plane_bindings = Vec::with_capacity(objects.planes.len());
    for handle in objects.planes {
        let id = u32::from(*handle);
        let state = snapshot.planes.iter().find(|state| state.object_id == id)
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
