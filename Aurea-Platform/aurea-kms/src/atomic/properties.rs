// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Resolution of the kernel's per-object atomic property catalog.

use crate::DrmPropertyDescriptor;

/// Why a required atomic property could not be resolved safely.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KmsAtomicPropertyError {
    Missing { object_id: u32, name: String },
    Duplicate { object_id: u32, name: String },
    NotAtomic { object_id: u32, name: String },
    Immutable { object_id: u32, name: String },
}

impl std::fmt::Display for KmsAtomicPropertyError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Missing { object_id, name } => {
                write!(f, "DRM object {object_id} has no {name} property")
            }
            Self::Duplicate { object_id, name } => write!(
                f,
                "DRM object {object_id} exposes duplicate {name} properties"
            ),
            Self::NotAtomic { object_id, name } => {
                write!(f, "DRM object {object_id} property {name} is not atomic")
            }
            Self::Immutable { object_id, name } => {
                write!(f, "DRM object {object_id} property {name} is immutable")
            }
        }
    }
}

impl std::error::Error for KmsAtomicPropertyError {}

/// Resolves one required property by its kernel-defined name.
///
/// Property IDs are device/object-instance scoped and must be discarded when
/// the descriptor is closed or the object is rediscovered. Only mutable
/// properties advertised as atomic are accepted for writes.
pub fn resolve_atomic_property(
    object_id: u32,
    properties: &[DrmPropertyDescriptor],
    required_name: &str,
) -> Result<u32, KmsAtomicPropertyError> {
    let mut matches = properties
        .iter()
        .filter(|property| property.name == required_name);
    let property = matches
        .next()
        .ok_or_else(|| KmsAtomicPropertyError::Missing {
            object_id,
            name: required_name.to_owned(),
        })?;
    if matches.next().is_some() {
        return Err(KmsAtomicPropertyError::Duplicate {
            object_id,
            name: required_name.to_owned(),
        });
    }
    if !property.atomic {
        return Err(KmsAtomicPropertyError::NotAtomic {
            object_id,
            name: required_name.to_owned(),
        });
    }
    if !property.mutable {
        return Err(KmsAtomicPropertyError::Immutable {
            object_id,
            name: required_name.to_owned(),
        });
    }
    Ok(property.id)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn property(id: u32, name: &str, mutable: bool, atomic: bool) -> DrmPropertyDescriptor {
        DrmPropertyDescriptor {
            id,
            name: name.into(),
            current_value: 0,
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
}
