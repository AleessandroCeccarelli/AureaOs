// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop composition
// Copyright (C) 2026 Alessandro Ceccarelli

//! Resolves persisted monitor preferences against one exact discovery batch.

use aurea_desktop_api::display::{
    DisplayCapabilities, DisplayManagementMode, DisplayMode, DisplayPolicyContext,
    DisplayRefreshPolicy, DisplayScale,
};
use aurea_display::{
    DisplayConnectorPreferenceResolutionState, DisplayPreferenceResolver,
    DisplayPreferencesSnapshot, PersistedRefreshPolicy,
};
use aurea_drm::{DrmConnectorId, DrmConnectorStatus, DrmDeviceIdentity};

use super::super::capabilities::DisplayConnectorCapabilitySnapshot;
use super::outcome::{DisplayConnectorPolicyDecision, DisplayConnectorPolicyState};

/// Pure policy projection. Storage ownership and capability/context collection
/// remain outside this manager and are supplied explicitly by composition.
pub(crate) struct DisplayPolicyProvider;

impl DisplayPolicyProvider {
    /// Resolves one decision per capability entry, preserving exact input order.
    ///
    /// The capability and context slices must be aligned with connectors.
    /// Sink-declared EDID capabilities are intentionally not substituted for
    /// effective active-pipeline capabilities. Missing inputs remain explicit.
    pub(crate) fn resolve(
        saved: &DisplayPreferencesSnapshot,
        connectors: &[DisplayConnectorCapabilitySnapshot],
        effective_capabilities: &[Option<DisplayCapabilities>],
        contexts: &[Option<DisplayPolicyContext>],
    ) -> Result<Vec<DisplayConnectorPolicyDecision>, DisplayPolicyProviderError> {
        if effective_capabilities.len() != connectors.len() || contexts.len() != connectors.len() {
            return Err(DisplayPolicyProviderError::InputLengthMismatch);
        }
        validate_saved_preferences(saved)?;
        validate_discovery_batch(connectors)?;

        let identities = connectors
            .iter()
            .map(|connector| connector.identity_evidence.clone())
            .collect::<Vec<_>>();
        let resolutions = DisplayPreferenceResolver::resolve_connectors(saved, &identities);

        let mut decisions = Vec::with_capacity(connectors.len());
        for (index, connector) in connectors.iter().enumerate() {
            let resolution = &resolutions[index];
            let mut decision = DisplayConnectorPolicyDecision {
                connector: connector.connector,
                state: DisplayConnectorPolicyState::NeedsConfiguration,
                enabled: false,
                position_x: None,
                position_y: None,
                scale_numerator: None,
                management: None,
                requested_mode: None,
                refresh: None,
                capabilities: None,
                context: None,
                clone_group_index: None,
            };

            if connector.status != DrmConnectorStatus::Connected {
                decision.state = DisplayConnectorPolicyState::Disconnected;
                decisions.push(decision);
                continue;
            }

            let preference = match resolution.state {
                DisplayConnectorPreferenceResolutionState::IdentityUnavailable => {
                    decision.state = DisplayConnectorPolicyState::IdentityUnavailable;
                    decisions.push(decision);
                    continue;
                }
                DisplayConnectorPreferenceResolutionState::Ambiguous => {
                    decision.state = DisplayConnectorPolicyState::AmbiguousIdentity;
                    decisions.push(decision);
                    continue;
                }
                DisplayConnectorPreferenceResolutionState::Missing => {
                    decision.state = DisplayConnectorPolicyState::NeedsConfiguration;
                    decisions.push(decision);
                    continue;
                }
                DisplayConnectorPreferenceResolutionState::Matched => {
                    let Some(preference) = resolution.preference else {
                        decision.state = DisplayConnectorPolicyState::AmbiguousIdentity;
                        decisions.push(decision);
                        continue;
                    };
                    preference
                }
            };

            decision.enabled = preference.enabled;
            decision.position_x = Some(preference.position_x);
            decision.position_y = Some(preference.position_y);
            decision.scale_numerator = Some(preference.scale_numerator);

            if DisplayScale::new(preference.scale_numerator).is_none() {
                decision.state = DisplayConnectorPolicyState::InvalidScale;
                decisions.push(decision);
                continue;
            }

            if !preference.enabled {
                decision.state = DisplayConnectorPolicyState::Disabled;
                decisions.push(decision);
                continue;
            }

            let requested_mode = match preference.mode {
                Some(mode) => {
                    let Some(mode) =
                        DisplayMode::new(mode.width, mode.height, mode.refresh_millihz)
                    else {
                        decision.state = DisplayConnectorPolicyState::InvalidPersistedMode;
                        decisions.push(decision);
                        continue;
                    };
                    if !connector.supported_modes.contains(&mode) {
                        decision.state = DisplayConnectorPolicyState::RequestedModeUnavailable;
                        decisions.push(decision);
                        continue;
                    }
                    Some(mode)
                }
                None => None,
            };

            let refresh = match preference.refresh_policy {
                PersistedRefreshPolicy::Automatic => DisplayRefreshPolicy::Automatic,
                PersistedRefreshPolicy::Fixed => {
                    if requested_mode.is_none() {
                        decision.state = DisplayConnectorPolicyState::FixedRefreshNeedsMode;
                        decisions.push(decision);
                        continue;
                    }
                    DisplayRefreshPolicy::Fixed
                }
                PersistedRefreshPolicy::PreferVariable => DisplayRefreshPolicy::PreferVariable,
            };

            let capabilities = match effective_capabilities[index] {
                Some(capabilities) => capabilities,
                None => {
                    decision.state = DisplayConnectorPolicyState::EffectiveCapabilitiesUnavailable;
                    decisions.push(decision);
                    continue;
                }
            };

            if refresh == DisplayRefreshPolicy::PreferVariable
                && capabilities.variable_refresh.is_none()
            {
                decision.state = DisplayConnectorPolicyState::VariableRefreshUnavailable;
                decisions.push(decision);
                continue;
            }

            let Some(context) = contexts[index] else {
                decision.state = DisplayConnectorPolicyState::PolicyContextUnavailable;
                decisions.push(decision);
                continue;
            };

            if let Some(identity) = resolution.identity.as_ref() {
                if let Some((group_index, group)) = saved
                    .layout
                    .clone_groups
                    .iter()
                    .enumerate()
                    .find(|(_, group)| group.members().contains(identity))
                {
                    let complete = group.members().iter().all(|member| {
                        let mut matches = resolutions
                            .iter()
                            .enumerate()
                            .filter(|(_, item)| item.identity.as_ref() == Some(member));
                        matches.next().is_some_and(|(member_index, item)| {
                            connectors[member_index].status == DrmConnectorStatus::Connected
                                && item.state == DisplayConnectorPreferenceResolutionState::Matched
                                && item.preference.is_some_and(|value| value.enabled)
                        }) && matches.next().is_none()
                    });
                    if !complete {
                        decision.state = DisplayConnectorPolicyState::CloneGroupIncomplete;
                        decisions.push(decision);
                        continue;
                    }
                    decision.clone_group_index = Some(group_index);
                }
            }

            decision.management = Some(if requested_mode.is_some() {
                DisplayManagementMode::Manual
            } else {
                DisplayManagementMode::Automatic
            });
            decision.requested_mode = requested_mode;
            decision.refresh = Some(refresh);
            decision.capabilities = Some(capabilities.clone());
            decision.context = Some(context);
            decision.state = DisplayConnectorPolicyState::Ready;
            decisions.push(decision);
        }

        Ok(decisions)
    }
}

/// Structural input error; per-connector policy failures are returned as states.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DisplayPolicyProviderError {
    InputLengthMismatch,
    InvalidPersistentLayout,
    PrimaryLayoutMismatch,
    MissingLayoutPreference,
    DuplicateConnector {
        device: DrmDeviceIdentity,
        connector: DrmConnectorId,
    },
    MixedDiscoveryRevision {
        device: DrmDeviceIdentity,
    },
}

/// Rejects snapshots that could not have been produced by the durable
/// preferences manager. Public snapshot fields make this boundary validation
/// necessary: callers may assemble snapshots without using the storage owner.
fn validate_saved_preferences(
    saved: &DisplayPreferencesSnapshot,
) -> Result<(), DisplayPolicyProviderError> {
    if !saved.layout.validate() {
        return Err(DisplayPolicyProviderError::InvalidPersistentLayout);
    }
    if saved.primary != saved.layout.primary {
        return Err(DisplayPolicyProviderError::PrimaryLayoutMismatch);
    }

    for identity in saved.layout.primary.iter().chain(
        saved
            .layout
            .clone_groups
            .iter()
            .flat_map(|group| group.members()),
    ) {
        if !saved
            .monitors
            .iter()
            .any(|(saved_identity, _)| saved_identity == identity)
        {
            return Err(DisplayPolicyProviderError::MissingLayoutPreference);
        }
    }

    Ok(())
}

/// Rejects duplicate connector identities and mixed revisions before policy
/// matching. Connector index is meaningful only inside this validated batch.
fn validate_discovery_batch(
    connectors: &[DisplayConnectorCapabilitySnapshot],
) -> Result<(), DisplayPolicyProviderError> {
    let mut seen = std::collections::HashSet::with_capacity(connectors.len());
    let mut revisions = std::collections::HashMap::with_capacity(connectors.len());
    for connector in connectors {
        if !seen.insert((connector.device, connector.connector)) {
            return Err(DisplayPolicyProviderError::DuplicateConnector {
                device: connector.device,
                connector: connector.connector,
            });
        }
        if let Some(revision) = revisions.insert(connector.device, connector.discovery_revision)
            && revision != connector.discovery_revision
        {
            return Err(DisplayPolicyProviderError::MixedDiscoveryRevision {
                device: connector.device,
            });
        }
    }
    Ok(())
}
