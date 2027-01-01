// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Resolves saved physical-unit preferences without guessing runtime identity.

use std::collections::BTreeMap;

use aurea_desktop_api::display::{DisplayId, DisplayIdentityEvidence};

use super::super::{DisplayPhysicalUnitKey, DisplayPreferencesSnapshot};
use super::outcome::{
    DisplayConnectorPreferenceResolution, DisplayConnectorPreferenceResolutionState,
    DisplayPreferenceResolution, DisplayPreferenceResolutionState,
};

/// Pure resolver for one complete current-output identity observation.
pub struct DisplayPreferenceResolver;

impl DisplayPreferenceResolver {
    /// Resolves connector evidence before output publication.
    ///
    /// The returned index corresponds exactly to the caller's input slice.
    /// No DisplayId is allocated or required. Both duplicate live identities
    /// and duplicate saved records are reported as Ambiguous; missing serial
    /// evidence is distinct from a known monitor with no saved preference.
    pub fn resolve_connectors(
        saved: &DisplayPreferencesSnapshot,
        current: &[Option<DisplayIdentityEvidence>],
    ) -> Vec<DisplayConnectorPreferenceResolution> {
        let mut current_by_key = BTreeMap::<DisplayPhysicalUnitKey, Vec<usize>>::new();
        for (index, evidence) in current.iter().enumerate() {
            if let Some(key) = evidence
                .as_ref()
                .and_then(DisplayPhysicalUnitKey::from_evidence)
            {
                current_by_key.entry(key).or_default().push(index);
            }
        }

        let mut saved_by_key = BTreeMap::<DisplayPhysicalUnitKey, Vec<_>>::new();
        for (identity, preference) in &saved.monitors {
            saved_by_key
                .entry(identity.clone())
                .or_default()
                .push(*preference);
        }

        current
            .iter()
            .enumerate()
            .map(|(index, evidence)| {
                let identity = evidence
                    .as_ref()
                    .and_then(DisplayPhysicalUnitKey::from_evidence);
                let Some(key) = identity.as_ref() else {
                    return DisplayConnectorPreferenceResolution {
                        connector_index: index,
                        identity: None,
                        preference: None,
                        state: DisplayConnectorPreferenceResolutionState::IdentityUnavailable,
                    };
                };

                let live_count = current_by_key.get(key).map_or(0, Vec::len);
                let saved_records = saved_by_key.get(key).map(Vec::as_slice);
                let (preference, state) =
                    if live_count != 1 || saved_records.is_some_and(|records| records.len() != 1) {
                        (None, DisplayConnectorPreferenceResolutionState::Ambiguous)
                    } else {
                        match saved_records {
                            Some([preference]) => (
                                Some(*preference),
                                DisplayConnectorPreferenceResolutionState::Matched,
                            ),
                            None | Some([]) => {
                                (None, DisplayConnectorPreferenceResolutionState::Missing)
                            }
                            Some(_) => (None, DisplayConnectorPreferenceResolutionState::Ambiguous),
                        }
                    };

                DisplayConnectorPreferenceResolution {
                    connector_index: index,
                    identity,
                    preference,
                    state,
                }
            })
            .collect()
    }

    /// Resolves each stored preference against the supplied current outputs.
    ///
    /// Duplicate serial-qualified keys are ambiguous even when they originate
    /// on different DRM devices. Outputs without serial-qualified identity are
    /// intentionally excluded and cannot receive unattended preferences.
    pub fn resolve(
        saved: &DisplayPreferencesSnapshot,
        current: &[(DisplayId, DisplayIdentityEvidence)],
    ) -> Vec<DisplayPreferenceResolution> {
        let mut current_by_key = BTreeMap::<DisplayPhysicalUnitKey, Vec<DisplayId>>::new();
        for (display_id, evidence) in current {
            if let Some(key) = DisplayPhysicalUnitKey::from_evidence(evidence) {
                current_by_key.entry(key).or_default().push(*display_id);
            }
        }

        saved
            .monitors
            .iter()
            .map(|(identity, preference)| {
                let state = match current_by_key.get(identity).map(Vec::as_slice) {
                    None | Some([]) => DisplayPreferenceResolutionState::Missing,
                    Some([display_id]) => DisplayPreferenceResolutionState::Matched(*display_id),
                    Some(_) => DisplayPreferenceResolutionState::Ambiguous,
                };
                DisplayPreferenceResolution {
                    identity: identity.clone(),
                    preference: *preference,
                    state,
                }
            })
            .collect()
    }
}
