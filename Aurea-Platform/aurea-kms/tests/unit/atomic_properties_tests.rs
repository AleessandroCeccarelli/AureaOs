// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — aurea-kms
// Copyright (C) 2026 Alessandro Ceccarelli

use super::*;

fn property(id: u32, name: &str, mutable: bool, atomic: bool) -> DrmPropertyDescriptor {
    DrmPropertyDescriptor {
        id,
        name: name.into(),
        current_value: 0,
        value_type: DrmPropertyValueType::Unknown,
        mutable,
        atomic,
    }
}

#[test]
fn resolves_only_the_exact_mutable_atomic_property() {
    let properties = [property(31, "CRTC_ID", true, true)];
    assert_eq!(resolve_atomic_property(9, &properties, "CRTC_ID"), Ok(31));
}

#[test]
fn rejects_missing_non_atomic_and_immutable_properties() {
    let properties = [
        property(31, "CRTC_ID", true, false),
        property(32, "MODE_ID", false, true),
    ];
    assert!(matches!(
        resolve_atomic_property(9, &properties, "FB_ID"),
        Err(KmsAtomicPropertyError::Missing { .. })
    ));
    assert!(matches!(
        resolve_atomic_property(9, &properties, "CRTC_ID"),
        Err(KmsAtomicPropertyError::NotAtomic { .. })
    ));
    assert!(matches!(
        resolve_atomic_property(9, &properties, "MODE_ID"),
        Err(KmsAtomicPropertyError::Immutable { .. })
    ));
}

#[test]
fn rejects_ambiguous_duplicate_names() {
    let properties = [
        property(31, "CRTC_ID", true, true),
        property(32, "CRTC_ID", true, true),
    ];
    assert!(matches!(
        resolve_atomic_property(9, &properties, "CRTC_ID"),
        Err(KmsAtomicPropertyError::Duplicate { .. })
    ));
}
