// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Safe interpretation helpers for raw DRM property observations.
//!
//! These helpers decode a property's declared value shape only. They do not
//! infer driver, link, sink or effective display capabilities.

use super::properties::{DrmPropertyDescriptor, DrmPropertyValueType};

/// Failure to resolve or decode one named property without ambiguity.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DrmPropertyLookupError {
    Missing {
        object_id: u32,
        name: String,
    },
    Duplicate {
        object_id: u32,
        name: String,
    },
    WrongType {
        object_id: u32,
        name: String,
        expected: &'static str,
    },
    InvalidBooleanValue {
        object_id: u32,
        name: String,
        value: u64,
    },
    ValueOutsideDeclaredRange {
        object_id: u32,
        name: String,
        value: u64,
    },
    EnumValueNotDeclared {
        object_id: u32,
        name: String,
        value: u64,
    },
    DuplicateEnumValue {
        object_id: u32,
        name: String,
        value: u64,
    },
}

impl std::fmt::Display for DrmPropertyLookupError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Missing { object_id, name } => {
                write!(f, "DRM object {object_id} does not expose property {name}")
            }
            Self::Duplicate { object_id, name } => write!(
                f,
                "DRM object {object_id} exposes property {name} more than once"
            ),
            Self::WrongType {
                object_id,
                name,
                expected,
            } => write!(
                f,
                "DRM property {name} on object {object_id} is not {expected}"
            ),
            Self::InvalidBooleanValue {
                object_id,
                name,
                value,
            } => write!(
                f,
                "DRM boolean property {name} on object {object_id} has invalid value {value}"
            ),
            Self::ValueOutsideDeclaredRange {
                object_id,
                name,
                value,
            } => write!(
                f,
                "DRM property {name} on object {object_id} has value {value} outside its declared range"
            ),
            Self::EnumValueNotDeclared {
                object_id,
                name,
                value,
            } => write!(
                f,
                "DRM enum property {name} on object {object_id} has undeclared value {value}"
            ),
            Self::DuplicateEnumValue {
                object_id,
                name,
                value,
            } => write!(
                f,
                "DRM enum property {name} on object {object_id} declares value {value} more than once"
            ),
        }
    }
}
impl std::error::Error for DrmPropertyLookupError {}

/// One unambiguous property observation, retaining the raw descriptor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DrmPropertyObservation {
    pub object_id: u32,
    pub descriptor: DrmPropertyDescriptor,
}

impl DrmPropertyObservation {
    /// Decodes a DRM boolean property, rejecting malformed values and types.
    pub fn boolean(&self) -> Result<bool, DrmPropertyLookupError> {
        if !matches!(&self.descriptor.value_type, DrmPropertyValueType::Boolean) {
            return Err(DrmPropertyLookupError::WrongType {
                object_id: self.object_id,
                name: self.descriptor.name.clone(),
                expected: "boolean",
            });
        }
        match self.descriptor.current_value {
            0 => Ok(false),
            1 => Ok(true),
            value => Err(DrmPropertyLookupError::InvalidBooleanValue {
                object_id: self.object_id,
                name: self.descriptor.name.clone(),
                value,
            }),
        }
    }

    /// Returns the exact kernel enum label for the current numeric value.
    /// Unknown values remain unresolved; no label is guessed.
    pub fn current_enum_name(&self) -> Option<&str> {
        let DrmPropertyValueType::Enum { values } = &self.descriptor.value_type else {
            return None;
        };
        let mut matches = values
            .iter()
            .filter(|entry| entry.value == self.descriptor.current_value);
        let entry = matches.next()?;
        if matches.next().is_some() {
            return None;
        }
        Some(entry.name.as_str())
    }

    /// Resolves the current enum value and rejects missing or duplicate declarations.
    pub fn current_enum_name_checked(&self) -> Result<&str, DrmPropertyLookupError> {
        let DrmPropertyValueType::Enum { values } = &self.descriptor.value_type else {
            return Err(DrmPropertyLookupError::WrongType {
                object_id: self.object_id,
                name: self.descriptor.name.clone(),
                expected: "enum",
            });
        };
        let mut matches = values
            .iter()
            .filter(|entry| entry.value == self.descriptor.current_value);
        let entry = matches
            .next()
            .ok_or_else(|| DrmPropertyLookupError::EnumValueNotDeclared {
                object_id: self.object_id,
                name: self.descriptor.name.clone(),
                value: self.descriptor.current_value,
            })?;
        if matches.next().is_some() {
            return Err(DrmPropertyLookupError::DuplicateEnumValue {
                object_id: self.object_id,
                name: self.descriptor.name.clone(),
                value: self.descriptor.current_value,
            });
        }
        Ok(entry.name.as_str())
    }

    /// Confirms whether the raw current value lies inside a declared unsigned range.
    pub fn unsigned_range_contains_current(&self) -> Result<bool, DrmPropertyLookupError> {
        let DrmPropertyValueType::UnsignedRange { minimum, maximum } = &self.descriptor.value_type
        else {
            return Err(DrmPropertyLookupError::WrongType {
                object_id: self.object_id,
                name: self.descriptor.name.clone(),
                expected: "unsigned range",
            });
        };
        if self.descriptor.current_value < *minimum || self.descriptor.current_value > *maximum {
            return Err(DrmPropertyLookupError::ValueOutsideDeclaredRange {
                object_id: self.object_id,
                name: self.descriptor.name.clone(),
                value: self.descriptor.current_value,
            });
        }
        Ok(true)
    }

    /// Confirms whether the current value lies inside a declared signed range.
    ///
    /// The raw DRM value is unsigned; values that cannot be represented as
    /// i64 are rejected instead of being reinterpreted or truncated.
    pub fn signed_range_contains_current(&self) -> Result<bool, DrmPropertyLookupError> {
        let DrmPropertyValueType::SignedRange { minimum, maximum } = &self.descriptor.value_type
        else {
            return Err(DrmPropertyLookupError::WrongType {
                object_id: self.object_id,
                name: self.descriptor.name.clone(),
                expected: "signed range",
            });
        };
        let value = i64::try_from(self.descriptor.current_value).map_err(|_| {
            DrmPropertyLookupError::ValueOutsideDeclaredRange {
                object_id: self.object_id,
                name: self.descriptor.name.clone(),
                value: self.descriptor.current_value,
            }
        })?;
        if value < *minimum || value > *maximum {
            return Err(DrmPropertyLookupError::ValueOutsideDeclaredRange {
                object_id: self.object_id,
                name: self.descriptor.name.clone(),
                value: self.descriptor.current_value,
            });
        }
        Ok(true)
    }
}

/// Resolves one property by exact name and rejects missing or duplicate matches.
pub fn observe_property(
    object_id: u32,
    properties: &[DrmPropertyDescriptor],
    name: &str,
) -> Result<DrmPropertyObservation, DrmPropertyLookupError> {
    let mut matches = properties.iter().filter(|property| property.name == name);
    let descriptor = matches
        .next()
        .ok_or_else(|| DrmPropertyLookupError::Missing {
            object_id,
            name: name.to_owned(),
        })?;
    if matches.next().is_some() {
        return Err(DrmPropertyLookupError::Duplicate {
            object_id,
            name: name.to_owned(),
        });
    }
    Ok(DrmPropertyObservation {
        object_id,
        descriptor: descriptor.clone(),
    })
}

/// Resolves a property by its snapshot-local kernel ID, rejecting duplicates.
pub fn observe_property_by_id(
    object_id: u32,
    properties: &[DrmPropertyDescriptor],
    property_id: u32,
) -> Result<DrmPropertyObservation, DrmPropertyLookupError> {
    let mut matches = properties
        .iter()
        .filter(|property| property.id == property_id);
    let descriptor = matches
        .next()
        .ok_or_else(|| DrmPropertyLookupError::Missing {
            object_id,
            name: format!("property-id:{property_id}"),
        })?;
    if matches.next().is_some() {
        return Err(DrmPropertyLookupError::Duplicate {
            object_id,
            name: format!("property-id:{property_id}"),
        });
    }
    Ok(DrmPropertyObservation {
        object_id,
        descriptor: descriptor.clone(),
    })
}
