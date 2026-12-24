// SPDX-License-Identifier: GPL-3.0-or-later
//! Stable identity for an AURORA runtime service.

use std::fmt;

use crate::RuntimeError;

/// Stable runtime identity for one registered service.
#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct ServiceId(String);

impl ServiceId {
    /// Creates an identity; empty or surrounding whitespace is rejected.
    pub fn new(value: impl Into<String>) -> Result<Self, RuntimeError> {
        let value = value.into();
        if value.trim().is_empty() || value.trim() != value {
            return Err(RuntimeError::InvalidServiceId);
        }
        Ok(Self(value))
    }

    /// Returns the canonical identifier.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for ServiceId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}
