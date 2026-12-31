// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Stable physical-unit identity used as the durable preference key.

use aurea_desktop_api::display::DisplayIdentityEvidence;

/// Validated serial-qualified physical monitor key.
///
/// Connector paths and runtime Display/DRM identifiers are intentionally absent.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct DisplayPhysicalUnitKey(String);

impl DisplayPhysicalUnitKey {
    pub fn from_evidence(evidence: &DisplayIdentityEvidence) -> Option<Self> {
        evidence.persistent_unit_key().map(Self)
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub(crate) fn from_storage(value: String) -> Option<Self> {
        let mut parts = value.splitn(3, ':');
        let manufacturer = parts.next()?;
        let product = parts.next()?;
        let serial_hex = parts.next()?;
        if manufacturer.len() != 3
            || !manufacturer.bytes().all(|byte| byte.is_ascii_uppercase())
            || product.len() != 4
            || !product.bytes().all(|byte| byte.is_ascii_hexdigit())
            || serial_hex.is_empty()
            || serial_hex.len() % 2 != 0
            || !serial_hex.bytes().all(|byte| byte.is_ascii_hexdigit())
        {
            return None;
        }
        Some(Self(value))
    }
}

/// Identity paired with a preference record, retaining the exact physical key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DisplayPreferenceIdentity {
    pub unit: DisplayPhysicalUnitKey,
}
