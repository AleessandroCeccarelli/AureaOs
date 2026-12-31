// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Resolves saved physical-unit preferences without guessing runtime identity.

use std::collections::BTreeMap;

use aurea_desktop_api::display::{DisplayId, DisplayIdentityEvidence};

use super::super::{DisplayPhysicalUnitKey, DisplayPreferencesSnapshot};
use super::outcome::{DisplayPreferenceResolution, DisplayPreferenceResolutionState};

/// Pure resolver for one complete current-output identity observation.
pub struct DisplayPreferenceResolver;

impl DisplayPreferenceResolver {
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

        saved.monitors.iter().map(|(identity, preference)| {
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
        }).collect()
    }
}
