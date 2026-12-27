// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Canonical DRM property writes and request construction.

use drm::control::{
    RawResourceHandle, ResourceHandle,
    atomic::AtomicModeReq,
    property::{Handle as PropertyHandle, RawValue},
};

/// One property write requested by AureaOS policy.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DrmAtomicPropertyWrite {
    object_id: RawResourceHandle,
    property: PropertyHandle,
    value: RawValue,
}

impl DrmAtomicPropertyWrite {
    pub const fn new(
        object_id: RawResourceHandle,
        property: PropertyHandle,
        value: RawValue,
    ) -> Self {
        Self {
            object_id,
            property,
            value,
        }
    }
    pub const fn object_id(self) -> RawResourceHandle {
        self.object_id
    }
    pub const fn property(self) -> PropertyHandle {
        self.property
    }
    pub const fn value(self) -> RawValue {
        self.value
    }
}

/// Errors raised before an atomic request is sent to the kernel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DrmAtomicBuildError {
    EmptyRequest,
    WriteCountOverflow,
    DuplicateProperty { object_id: u32, property_id: u32 },
    ConflictingPropertyValue { object_id: u32, property_id: u32 },
}

impl std::fmt::Display for DrmAtomicBuildError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::EmptyRequest => f.write_str("DRM atomic request has no property writes"),
            Self::DuplicateProperty {
                object_id,
                property_id,
            } => write!(
                f,
                "DRM atomic request repeats property {property_id} on object {object_id}"
            ),
            Self::ConflictingPropertyValue {
                object_id,
                property_id,
            } => write!(
                f,
                "DRM atomic request assigns conflicting values to property {property_id} on object {object_id}"
            ),
        }
    }
}
impl std::error::Error for DrmAtomicBuildError {}

/// Canonical AureaOS-owned atomic property request.
///
/// This retains the exact validated property writes independently of drm-rs's
/// private request representation. The same canonical values can therefore
/// feed TEST_ONLY validation and the native UAPI submission adapter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AureaAtomicRequest {
    writes: Vec<DrmAtomicPropertyWrite>,
}

impl AureaAtomicRequest {
    /// Returns the canonical, deterministically ordered property writes.
    pub fn writes(&self) -> &[DrmAtomicPropertyWrite] {
        &self.writes
    }

    /// Builds the drm-rs request used for TEST_ONLY validation.
    pub(super) fn to_drm_request(&self) -> AtomicModeReq {
        let mut request = AtomicModeReq::new();
        for write in &self.writes {
            request.add_raw_property(write.object_id, write.property, write.value);
        }
        request
    }
}

/// Builds the canonical request after rejecting empty or duplicate property writes.
///
/// Object/property identifiers must have been resolved from the current
/// descriptor's property catalogs and must not survive descriptor recreation.
pub fn build_atomic_request(
    writes: &[DrmAtomicPropertyWrite],
) -> Result<AureaAtomicRequest, DrmAtomicBuildError> {
    if writes.is_empty() {
        return Err(DrmAtomicBuildError::EmptyRequest);
    }
    let mut ordered = writes.to_vec();
    ordered.sort_by_key(|write| (u32::from(write.object_id), u32::from(write.property)));
    for pair in ordered.windows(2) {
        if pair[0].object_id == pair[1].object_id && pair[0].property == pair[1].property {
            return Err(DrmAtomicBuildError::DuplicateProperty {
                object_id: u32::from(pair[0].object_id),
                property_id: u32::from(pair[0].property),
            });
        }
    }
    Ok(AureaAtomicRequest { writes: ordered })
}

/// Converts a property ID observed in the current DRM object's catalog into
/// drm-rs's typed property handle. Zero is never a valid kernel property ID.
///
/// The returned handle is only meaningful for the descriptor/object instance
/// from which the property catalog was read; callers must discard it on
/// disconnect, descriptor close or device reactivation.
pub fn property_handle_from_id(property_id: u32) -> Option<PropertyHandle> {
    std::num::NonZeroU32::new(property_id).map(PropertyHandle::from)
}

/// Creates a property write using a typed kernel resource handle.
pub fn property_write<H: ResourceHandle>(
    object: H,
    property: PropertyHandle,
    value: impl Into<RawValue>,
) -> DrmAtomicPropertyWrite {
    DrmAtomicPropertyWrite::new(object.into(), property, value.into())
}
