// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Runtime index of physical identity evidence for connected DRM outputs.

use crate::output::OutputId;
use aurea_desktop_api::display::DisplayIdentityEvidence;
use std::collections::HashMap;

/// Result of resolving a persisted physical-monitor key against live DRM outputs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PersistentDisplayLookup {
    /// Exactly one currently registered output has this unit identity.
    Unique(OutputId),
    /// No connected output currently matches the remembered key.
    NotFound,
    /// Multiple connected outputs report the same unit identity.
    Ambiguous,
    /// The current evidence does not contain a trustworthy unit serial.
    NeedsReview,
}

/// Associates transient output IDs with current hardware evidence.
/// OutputId is deliberately not a persistent monitor identifier.
#[derive(Debug, Default)]
pub struct DrmDisplayIdentityRegistry {
    entries: HashMap<OutputId, DisplayIdentityEvidence>,
}

impl DrmDisplayIdentityRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    /// Replaces evidence for one DRM device after successful reconciliation.
    pub fn replace_device(
        &mut self,
        device_id: u64,
        evidence: impl IntoIterator<Item = (OutputId, DisplayIdentityEvidence)>,
    ) {
        self.entries.retain(|id, _| (*id >> 32) as u64 != device_id);
        self.entries.extend(
            evidence
                .into_iter()
                .filter(|(id, _)| (*id >> 32) as u64 == device_id),
        );
    }

    pub fn remove(&mut self, output_id: OutputId) {
        self.entries.remove(&output_id);
    }
    pub fn get(&self, output_id: OutputId) -> Option<&DisplayIdentityEvidence> {
        self.entries.get(&output_id)
    }

    /// Resolves a persisted monitor key without relying on runtime output IDs
    /// or connector paths. A key is accepted only when exactly one live output
    /// reports the same serial-qualified physical identity.
    pub fn resolve_persistent_unit_key(&self, key: &str) -> PersistentDisplayLookup {
        let mut matches = self.entries.iter().filter(|(_, evidence)| {
            evidence
                .persistent_unit_key()
                .as_deref()
                .is_some_and(|candidate| candidate == key)
        });

        if let Some((output_id, _)) = matches.next() {
            if matches.next().is_some() {
                return PersistentDisplayLookup::Ambiguous;
            }
            return PersistentDisplayLookup::Unique(*output_id);
        }

        // A remembered serial-qualified key may encounter the same monitor
        // model with no readable EDID serial (for example, a KVM or a display
        // that suppresses serial data). That is not a match: it is a reason
        // to ask for manual confirmation rather than silently treating the
        // target as disconnected or selecting the model-only candidate.
        let mut parts = key.splitn(3, ':');
        let Some(manufacturer) = parts.next() else {
            return PersistentDisplayLookup::NotFound;
        };
        let Some(product) = parts
            .next()
            .and_then(|value| u16::from_str_radix(value, 16).ok())
        else {
            return PersistentDisplayLookup::NotFound;
        };
        if manufacturer.len() != 3 || !manufacturer.bytes().all(|byte| byte.is_ascii_uppercase()) {
            return PersistentDisplayLookup::NotFound;
        }
        let manufacturer = manufacturer.as_bytes();
        let same_model_without_serial = self.entries.values().any(|evidence| {
            evidence.manufacturer() == [manufacturer[0], manufacturer[1], manufacturer[2]]
                && evidence.product_code() == product
                && evidence.persistent_unit_key().is_none()
        });
        if same_model_without_serial {
            PersistentDisplayLookup::NeedsReview
        } else {
            PersistentDisplayLookup::NotFound
        }
    }

    /// Reports whether a live output lacks serial-qualified identity evidence.
    ///
    /// Callers use this when the user explicitly selects a monitor: the
    /// assignment may be kept for the current session, but must not be saved
    /// for unattended restoration.
    pub fn requires_manual_identity(&self, output_id: OutputId) -> bool {
        self.entries
            .get(&output_id)
            .is_none_or(|evidence| evidence.persistent_unit_key().is_none())
    }
    /// Returns serial-qualified monitor keys for every current output.
    ///
    /// Duplicate keys are intentionally retained here; the compositor filters
    /// them as a set before restoring any saved device assignment.
    pub fn persistent_output_keys(&self) -> Vec<(OutputId, String)> {
        self.entries
            .iter()
            .filter_map(|(output, evidence)| {
                evidence.persistent_unit_key().map(|key| (*output, key))
            })
            .collect()
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn evidence(serial: Option<&str>, connector: &str) -> DisplayIdentityEvidence {
        DisplayIdentityEvidence::new(connector, *b"ACM", 0x1234, serial.map(str::to_owned))
            .expect("valid display evidence")
    }

    #[test]
    fn persistent_key_resolves_unique_live_output_across_connector_changes() {
        let mut registry = DrmDisplayIdentityRegistry::new();
        let remembered = evidence(Some("UNIT-01"), "/sys/gpu0#DP-1");
        let key = remembered.persistent_unit_key().expect("unit key");
        registry.replace_device(
            1,
            [(
                0x0000_0001_0000_0001,
                evidence(Some("UNIT-01"), "/sys/gpu0#HDMI-A-1"),
            )],
        );

        assert_eq!(
            registry.resolve_persistent_unit_key(&key),
            PersistentDisplayLookup::Unique(0x0000_0001_0000_0001)
        );
    }

    #[test]
    fn duplicate_live_unit_keys_are_ambiguous() {
        let mut registry = DrmDisplayIdentityRegistry::new();
        let first = evidence(Some("UNIT-01"), "/sys/gpu0#DP-1");
        let second = evidence(Some("UNIT-01"), "/sys/gpu1#DP-1");
        let key = first.persistent_unit_key().expect("unit key");
        registry.replace_device(1, [(0x0000_0001_0000_0001, first)]);
        registry.replace_device(2, [(0x0000_0002_0000_0001, second)]);

        assert_eq!(
            registry.resolve_persistent_unit_key(&key),
            PersistentDisplayLookup::Ambiguous
        );
    }

    #[test]
    fn model_only_candidate_requires_manual_review_for_saved_unit_key() {
        let mut registry = DrmDisplayIdentityRegistry::new();
        registry.replace_device(
            1,
            [(0x0000_0001_0000_0001, evidence(None, "/sys/gpu0#DP-1"))],
        );

        assert_eq!(
            registry.resolve_persistent_unit_key("ACM:1234:554e49542d3031"),
            PersistentDisplayLookup::NeedsReview
        );
    }

    #[test]
    fn model_only_evidence_requires_manual_identity() {
        let mut registry = DrmDisplayIdentityRegistry::new();
        let output = 0x0000_0001_0000_0001;
        registry.replace_device(1, [(output, evidence(None, "/sys/gpu0#DP-1"))]);

        assert!(registry.requires_manual_identity(output));
        assert_eq!(
            registry.resolve_persistent_unit_key("ACM:1234:554e4954"),
            PersistentDisplayLookup::NeedsReview
        );
    }
}
