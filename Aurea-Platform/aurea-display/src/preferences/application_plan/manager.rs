// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Builds an all-or-nothing configuration candidate from durable preferences.

use std::collections::{BTreeMap, BTreeSet};

use aurea_desktop_api::display::{
    DisplayConfiguration, DisplayDescriptor, DisplayIdentityEvidence, DisplayLayout,
    DisplayManagementMode, DisplayMode, DisplayOutputConfiguration, DisplayPlacement,
    DisplayPosition, DisplayRefreshPolicy, DisplayScale,
};

use super::outcome::{
    DisplayPreferenceApplicationError as Error, DisplayPreferenceApplicationPlan,
};
use crate::preferences::{
    DisplayPhysicalUnitKey, DisplayPreferencesSnapshot, PersistedRefreshPolicy,
};

/// Prepares a complete configuration without mutating Display or KMS state.
pub struct DisplayPreferenceApplicationPlanner;

fn validate_saved_snapshot(saved: &DisplayPreferencesSnapshot) -> Result<(), Error> {
    if !saved.layout.validate() {
        return Err(Error::InvalidPersistentLayout);
    }
    if saved.primary != saved.layout.primary {
        return Err(Error::PrimaryLayoutMismatch);
    }

    let mut identities = BTreeSet::new();
    for (identity, _) in &saved.monitors {
        if !identities.insert(identity) {
            return Err(Error::DuplicateSavedIdentity);
        }
    }

    for identity in saved.layout.primary.iter().chain(
        saved
            .layout
            .clone_groups
            .iter()
            .flat_map(|group| group.members()),
    ) {
        if !identities.contains(identity) {
            return Err(Error::MissingLayoutPreference);
        }
    }
    Ok(())
}

impl DisplayPreferenceApplicationPlanner {
    /// The input must represent one complete inventory snapshot. Each descriptor
    /// is paired with the physical identity evidence collected for that output.
    ///
    /// The planner fails closed if a connected output lacks a unique saved
    /// preference. Clone membership is rejected until the transactional
    /// physical scanout-group application contract is exposed by Display API.
    pub fn prepare(
        saved: &DisplayPreferencesSnapshot,
        current: &[(DisplayDescriptor, DisplayIdentityEvidence)],
    ) -> Result<DisplayPreferenceApplicationPlan, Error> {
        validate_saved_snapshot(saved)?;
        let mut current_by_key = BTreeMap::<DisplayPhysicalUnitKey, Vec<&DisplayDescriptor>>::new();
        let mut current_ids = BTreeSet::new();
        let mut source_inventory = current.to_vec();
        source_inventory.sort_by_key(|(descriptor, _)| descriptor.id);

        for (descriptor, evidence) in current {
            if !current_ids.insert(descriptor.id) {
                return Err(Error::DuplicateCurrentDisplay);
            }
            if !descriptor.connected {
                continue;
            }
            if let Some(key) = DisplayPhysicalUnitKey::from_evidence(evidence) {
                current_by_key.entry(key).or_default().push(descriptor);
            } else {
                return Err(Error::MissingPreference);
            }
        }

        if !saved.layout.clone_groups.is_empty() {
            return Err(Error::CloneRestoreNotRepresentable);
        }

        let preferences = saved.monitors.iter().collect::<BTreeMap<_, _>>();
        let mut placements = Vec::new();
        let mut outputs = Vec::new();
        let mut all_enabled_have_fixed_mode = true;
        let mut resolved_primary = None;

        for (key, descriptors) in &current_by_key {
            let descriptor = match descriptors.as_slice() {
                [descriptor] => *descriptor,
                _ => return Err(Error::AmbiguousIdentity),
            };
            let preference = preferences.get(key).ok_or(Error::MissingPreference)?;
            let scale = DisplayScale::new(preference.scale_numerator).ok_or(Error::InvalidScale)?;
            let mode = match preference.mode {
                Some(saved_mode) => {
                    let requested = DisplayMode::new(
                        saved_mode.width,
                        saved_mode.height,
                        saved_mode.refresh_millihz,
                    )
                    .ok_or(Error::UnsupportedMode)?;
                    if !descriptor.supported_modes.contains(&requested) {
                        return Err(Error::UnsupportedMode);
                    }
                    Some(requested)
                }
                None => None,
            };
            let refresh_policy = match preference.refresh_policy {
                PersistedRefreshPolicy::Automatic => DisplayRefreshPolicy::Automatic,
                PersistedRefreshPolicy::Fixed => {
                    if preference.enabled && mode.is_none() {
                        return Err(Error::FixedRefreshNeedsMode);
                    }
                    DisplayRefreshPolicy::Fixed
                }
                PersistedRefreshPolicy::PreferVariable => {
                    if preference.enabled && !descriptor.supports_variable_refresh() {
                        return Err(Error::VariableRefreshUnavailable);
                    }
                    DisplayRefreshPolicy::PreferVariable
                }
            };

            if preference.enabled && mode.is_none() {
                all_enabled_have_fixed_mode = false;
            }
            placements.push(DisplayPlacement {
                display: descriptor.id,
                enabled: preference.enabled,
                position: DisplayPosition::new(preference.position_x, preference.position_y),
                scale,
            });
            outputs.push(DisplayOutputConfiguration {
                display: descriptor.id,
                mode,
                refresh_policy,
            });
            if saved.layout.primary.as_ref() == Some(key) {
                if !preference.enabled {
                    return Err(Error::DisabledPrimary);
                }
                resolved_primary = Some(descriptor.id);
            }
        }

        if saved.layout.primary.is_some() && resolved_primary.is_none() {
            return Err(Error::MissingPrimary);
        }
        let management_mode = if all_enabled_have_fixed_mode {
            DisplayManagementMode::Manual
        } else {
            DisplayManagementMode::Automatic
        };
        let configuration = DisplayConfiguration {
            management_mode,
            layout: DisplayLayout {
                placements,
                primary_display: resolved_primary,
            },
            outputs,
        };
        configuration
            .validate()
            .map_err(|_| Error::InvalidConfiguration)?;

        Ok(DisplayPreferenceApplicationPlan::new(
            configuration,
            source_inventory,
        ))
    }
}
