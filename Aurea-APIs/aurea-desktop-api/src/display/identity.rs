// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

//! Physical display identity evidence and conservative matching policy.

use super::DisplayId;
use std::fmt;

/// Hardware evidence used to associate a runtime output with a physical display.
///
/// The connector path scopes the observation to a hardware port. EDID fields
/// distinguish models and, when trustworthy, individual units. This value is
/// evidence only: callers must still detect duplicates before restoring state.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct DisplayIdentityEvidence {
    connector_path: String,
    manufacturer: [u8; 3],
    product_code: u16,
    serial: Option<String>,
}

impl fmt::Debug for DisplayIdentityEvidence {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("DisplayIdentityEvidence")
            .field("connector_path", &"[redacted]")
            .field("manufacturer", &self.manufacturer)
            .field("product_code", &self.product_code)
            .field("has_unit_serial", &self.serial.is_some())
            .finish()
    }
}

impl DisplayIdentityEvidence {
    /// Creates validated identity evidence.
    ///
    /// Empty connector paths and malformed manufacturer codes are rejected.
    /// A serial is retained only when it contains useful non-whitespace data.
    pub fn new(
        connector_path: impl Into<String>,
        manufacturer: [u8; 3],
        product_code: u16,
        serial: Option<String>,
    ) -> Option<Self> {
        let connector_path = connector_path.into();
        if connector_path.trim().is_empty()
            || !manufacturer.iter().all(|byte| byte.is_ascii_uppercase())
        {
            return None;
        }

        let serial = serial.and_then(|value| {
            let value = value.trim().to_owned();
            (!value.is_empty() && value != "0").then_some(value)
        });

        Some(Self {
            connector_path,
            manufacturer,
            product_code,
            serial,
        })
    }

    pub fn connector_path(&self) -> &str {
        &self.connector_path
    }

    pub const fn manufacturer(&self) -> [u8; 3] {
        self.manufacturer
    }

    pub const fn product_code(&self) -> u16 {
        self.product_code
    }

    pub fn serial(&self) -> Option<&str> {
        self.serial.as_deref()
    }

    /// Serial evidence permits automatic matching only after duplicate checks.
    pub fn has_unit_serial(&self) -> bool {
        self.serial.is_some()
    }

    /// Returns a stable, serial-qualified key for persisted per-monitor settings.
    ///
    /// Connector path is deliberately excluded so a monitor can move between
    /// ports. Model-only evidence is insufficient and returns None. Callers
    /// must still reject duplicate matching keys among currently connected
    /// outputs before restoring a setting.
    pub fn persistent_unit_key(&self) -> Option<String> {
        let serial = self.serial.as_deref()?;
        let serial_hex = serial
            .as_bytes()
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect::<String>();
        Some(format!(
            "{}:{:04x}:{serial_hex}",
            String::from_utf8_lossy(&self.manufacturer),
            self.product_code
        ))
    }
}

/// Outcome of matching a remembered physical display against current outputs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DisplayIdentityMatch {
    /// Exactly one current output has matching unit-level evidence.
    Unique(DisplayId),
    /// More than one output has the same unit-level evidence.
    Ambiguous,
    /// Evidence is insufficient for unattended restoration.
    NeedsReview,
    /// No current output matches the remembered evidence.
    NotFound,
}

/// Resolves a remembered identity conservatively against current observations.
pub struct DisplayIdentityResolver;

impl DisplayIdentityResolver {
    /// Resolves only identities with a non-empty unit serial and exactly one
    /// matching current output. Connector/model-only matches require review.
    pub fn resolve(
        remembered: &DisplayIdentityEvidence,
        current: &[(DisplayId, DisplayIdentityEvidence)],
    ) -> DisplayIdentityMatch {
        if !remembered.has_unit_serial() {
            return DisplayIdentityMatch::NeedsReview;
        }

        let mut matches = current.iter().filter(|(_, evidence)| {
            evidence.manufacturer == remembered.manufacturer
                && evidence.product_code == remembered.product_code
                && evidence.serial == remembered.serial
        });

        let Some((display_id, _)) = matches.next() else {
            return DisplayIdentityMatch::NotFound;
        };

        if matches.next().is_some() {
            return DisplayIdentityMatch::Ambiguous;
        }

        DisplayIdentityMatch::Unique(*display_id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn evidence(serial: Option<&str>, connector: &str) -> DisplayIdentityEvidence {
        DisplayIdentityEvidence::new(connector, *b"ACM", 0x1234, serial.map(str::to_owned))
            .expect("valid test identity")
    }

    #[test]
    fn persistent_key_requires_unit_serial_and_ignores_connector_path() {
        let first = evidence(Some("UNIT:01"), "/sys/gpu0#DP-1");
        let moved = evidence(Some("UNIT:01"), "/sys/gpu0#HDMI-A-1");
        let model_only = evidence(None, "/sys/gpu0#DP-1");

        assert_eq!(first.persistent_unit_key(), moved.persistent_unit_key());
        assert!(first.persistent_unit_key().is_some());
        assert_eq!(model_only.persistent_unit_key(), None);
    }

    #[test]
    fn persistent_key_encodes_serial_without_delimiter_collisions() {
        let first = evidence(Some("A:B"), "/sys/gpu0#DP-1");
        let second = evidence(Some("A"), "/sys/gpu0#DP-1");
        assert_ne!(first.persistent_unit_key(), second.persistent_unit_key());
    }

    #[test]
    fn debug_output_redacts_connector_path_and_unit_serial() {
        let evidence = evidence(Some("PRIVATE-SERIAL-8472"), "/sys/devices/private-port");
        let debug = format!("{evidence:?}");

        assert!(!debug.contains("PRIVATE-SERIAL-8472"));
        assert!(!debug.contains("/sys/devices/private-port"));
        assert!(debug.contains("[redacted]"));
        assert!(debug.contains("has_unit_serial"));
    }

    #[test]
    fn resolver_rejects_duplicate_unit_serials() {
        let remembered = evidence(Some("UNIT-01"), "/sys/gpu0#DP-1");
        let current = vec![
            (DisplayId(1), evidence(Some("UNIT-01"), "/sys/gpu0#DP-1")),
            (DisplayId(2), evidence(Some("UNIT-01"), "/sys/gpu1#DP-1")),
        ];
        assert_eq!(
            DisplayIdentityResolver::resolve(&remembered, &current),
            DisplayIdentityMatch::Ambiguous
        );
    }
}
