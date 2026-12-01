// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Thread-safe public display-manager bridge to the Calloop-owned KMS pipeline.

use std::{
    collections::BTreeMap,
    sync::{
        Arc, Mutex, RwLock,
        mpsc::{Receiver, Sender},
    },
};

use crate::{
    output::scale::ScaleFactor,
    output::{
        OutputId, OutputMode,
        manager::{OutputConfiguration, OutputScale},
    },
};
use aurea_desktop_api::display::{
    DisplayConfiguration, DisplayEvent, DisplayId, DisplayManager, DisplayManagerError,
    DisplayManagerSnapshot, DisplayPolicyContext, select_display_mode,
};

use super::display_configuration::DisplayConfigurationHandle;

/// Public, cloneable display service handle.
///
/// Configuration is translated into compositor-native output requests and
/// completed asynchronously by the Calloop owner. The caller may wait for the
/// result; the Wayland event loop itself never waits for a VBlank.
#[derive(Clone)]
pub struct CompositorDisplayManager {
    configuration: DisplayConfigurationHandle,
    snapshot: Arc<RwLock<DisplayManagerSnapshot>>,
    output_ids: Arc<RwLock<BTreeMap<DisplayId, OutputId>>>,
    subscribers: Arc<Mutex<Vec<Sender<DisplayEvent>>>>,
}

impl CompositorDisplayManager {
    pub(super) fn new(
        configuration: DisplayConfigurationHandle,
        snapshot: Arc<RwLock<DisplayManagerSnapshot>>,
        output_ids: Arc<RwLock<BTreeMap<DisplayId, OutputId>>>,
        subscribers: Arc<Mutex<Vec<Sender<DisplayEvent>>>>,
    ) -> Self {
        Self {
            configuration,
            snapshot,
            output_ids,
            subscribers,
        }
    }

    fn translate(
        &self,
        request: DisplayConfiguration,
    ) -> Result<Vec<(OutputId, OutputConfiguration)>, DisplayManagerError> {
        request.validate()?;
        // Keep the lock order identical to reconcile_manager: output IDs
        // first, then the snapshot. This prevents a hotplug reconciliation
        // from deadlocking against a concurrent display configuration request.
        let output_ids = self
            .output_ids
            .read()
            .map_err(|_| DisplayManagerError::ConfigurationRejected)?;
        let snapshot = self
            .snapshot
            .read()
            .map_err(|_| DisplayManagerError::ConfigurationRejected)?;

        // The output manager currently has no primary-output transaction.
        // Reject a change instead of returning success while leaving pointer
        // placement and the published primary-display policy unchanged.
        if request.layout.primary_display != snapshot.configuration.layout.primary_display {
            return Err(DisplayManagerError::ConfigurationRejected);
        }

        let mut translated = Vec::with_capacity(request.outputs.len());
        for requested in &request.outputs {
            let output_id = *output_ids
                .get(&requested.display)
                .ok_or(DisplayManagerError::UnknownDisplay)?;
            let descriptor = snapshot
                .displays
                .iter()
                .find(|display| display.id == requested.display && display.connected)
                .ok_or(DisplayManagerError::UnknownDisplay)?;
            let placement = request
                .layout
                .placements
                .iter()
                .find(|placement| placement.display == requested.display)
                .ok_or(DisplayManagerError::UnknownDisplay)?;
            let current_placement = snapshot
                .configuration
                .layout
                .placements
                .iter()
                .find(|current| current.display == requested.display)
                .ok_or(DisplayManagerError::UnknownDisplay)?;
            let current_output = snapshot
                .configuration
                .outputs
                .iter()
                .find(|current| current.display == requested.display)
                .ok_or(DisplayManagerError::UnknownDisplay)?;

            // Output enable/disable requires a separate native CRTC lifecycle
            // transaction. Reject it rather than changing only Wayland state.
            if placement.enabled != current_placement.enabled {
                return Err(DisplayManagerError::ConfigurationRejected);
            }

            // A snapshot always contains the current mode. When a caller
            // changes only scale or position, preserve that exact mode instead
            // of allowing Automatic policy to silently choose another refresh
            // rate. Setting mode=None explicitly requests automatic reselection.
            let selection_management_mode = if request.management_mode
                == aurea_desktop_api::display::DisplayManagementMode::Automatic
                && requested.mode.is_some()
                && requested.mode == current_output.mode
            {
                aurea_desktop_api::display::DisplayManagementMode::Manual
            } else {
                request.management_mode
            };
            let selected = select_display_mode(
                descriptor,
                selection_management_mode,
                requested.mode,
                // The renderer currently supports fixed-refresh KMS modes only.
                // Keep VRR policy preferences recorded, but never let a capability
                // descriptor make the service claim or select an unimplemented
                // variable-refresh presentation path.
                aurea_desktop_api::display::DisplayRefreshPolicy::Fixed,
                DisplayPolicyContext::default(),
            )
            .map_err(|_| DisplayManagerError::InvalidMode)?;
            let mode = selected.mode();
            let native_mode = OutputMode::new(mode.width(), mode.height(), mode.refresh_millihz())
                .ok_or(DisplayManagerError::InvalidMode)?;
            let scale = ScaleFactor::new(placement.scale.numerator())
                .ok_or(DisplayManagerError::ConfigurationRejected)?;

            translated.push((
                output_id,
                OutputConfiguration {
                    mode: Some(native_mode),
                    scale: Some(OutputScale::Fractional(scale)),
                    position: Some((placement.position.x, placement.position.y)),
                    ..OutputConfiguration::default()
                },
            ));
        }

        Ok(translated)
    }
}

impl DisplayManager for CompositorDisplayManager {
    fn snapshot(&self) -> DisplayManagerSnapshot {
        self.snapshot
            .read()
            .map(|snapshot| snapshot.clone())
            .unwrap_or_else(|_| DisplayManagerSnapshot {
                displays: Vec::new(),
                configuration: DisplayConfiguration {
                    management_mode: Default::default(),
                    layout: Default::default(),
                    outputs: Vec::new(),
                },
            })
    }

    fn apply_configuration(
        &self,
        configuration: DisplayConfiguration,
    ) -> Result<(), DisplayManagerError> {
        let management_mode = configuration.management_mode;
        let primary_display = configuration.layout.primary_display;
        let refresh_policies = configuration
            .outputs
            .iter()
            .map(|output| (output.display, output.refresh_policy))
            .collect::<BTreeMap<_, _>>();
        let translated = self.translate(configuration)?;
        let completion = self
            .configuration
            .submit(translated)
            .map_err(|_| DisplayManagerError::ApplyFailed)?;
        match completion.recv() {
            Ok(Ok(())) => {
                if let Ok(mut snapshot) = self.snapshot.write() {
                    snapshot.configuration.management_mode = management_mode;
                    snapshot.configuration.layout.primary_display = primary_display;
                    for output in &mut snapshot.configuration.outputs {
                        if let Some(policy) = refresh_policies.get(&output.display) {
                            output.refresh_policy = *policy;
                        }
                    }
                }
                Ok(())
            }
            Ok(Err(message)) if message.to_ascii_lowercase().contains("rollback failed") => {
                Err(DisplayManagerError::RollbackFailed)
            }
            Ok(Err(_)) | Err(_) => Err(DisplayManagerError::ApplyFailed),
        }
    }

    fn subscribe(&self) -> Receiver<DisplayEvent> {
        let (sender, receiver) = std::sync::mpsc::channel();
        if let Ok(mut subscribers) = self.subscribers.lock() {
            subscribers.push(sender);
        }
        receiver
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use aurea_desktop_api::display::{
        DisplayCapabilities, DisplayConnector, DisplayDescriptor, DisplayLayout,
        DisplayManagementMode, DisplayMode, DisplayOutputConfiguration, DisplayPlacement,
        DisplayPosition, DisplayRefreshPolicy, DisplayScale,
    };

    fn manager() -> CompositorDisplayManager {
        let display_id = DisplayId(7);
        let second_display_id = DisplayId(8);
        let mode = DisplayMode::new(1920, 1080, 60_000).unwrap();
        let high_refresh = DisplayMode::new(1920, 1080, 120_000).unwrap();
        let snapshot = DisplayManagerSnapshot {
            displays: vec![
                DisplayDescriptor {
                    id: display_id,
                    name: "DP-1".to_owned(),
                    connector: DisplayConnector::DisplayPort,
                    connected: true,
                    supported_modes: vec![mode, high_refresh],
                    current_mode: Some(high_refresh),
                    capabilities: DisplayCapabilities::default(),
                },
                DisplayDescriptor {
                    id: second_display_id,
                    name: "HDMI-A-1".to_owned(),
                    connector: DisplayConnector::Hdmi,
                    connected: true,
                    supported_modes: vec![mode],
                    current_mode: Some(mode),
                    capabilities: DisplayCapabilities::default(),
                },
            ],
            configuration: DisplayConfiguration {
                management_mode: DisplayManagementMode::Automatic,
                layout: DisplayLayout {
                    placements: vec![
                        DisplayPlacement {
                            display: display_id,
                            enabled: true,
                            position: DisplayPosition::new(0, 0),
                            scale: DisplayScale::from_percent(100).unwrap(),
                        },
                        DisplayPlacement {
                            display: second_display_id,
                            enabled: true,
                            position: DisplayPosition::new(1920, 0),
                            scale: DisplayScale::from_percent(100).unwrap(),
                        },
                    ],
                    primary_display: Some(display_id),
                },
                outputs: vec![
                    DisplayOutputConfiguration {
                        display: display_id,
                        mode: Some(high_refresh),
                        refresh_policy: DisplayRefreshPolicy::Automatic,
                    },
                    DisplayOutputConfiguration {
                        display: second_display_id,
                        mode: Some(mode),
                        refresh_policy: DisplayRefreshPolicy::Automatic,
                    },
                ],
            },
        };
        let (configuration, _receiver) = super::super::display_configuration::request_channel();
        CompositorDisplayManager::new(
            configuration,
            Arc::new(RwLock::new(snapshot)),
            Arc::new(RwLock::new(BTreeMap::from([
                (display_id, 42),
                (second_display_id, 43),
            ]))),
            Arc::new(Mutex::new(Vec::new())),
        )
    }

    #[test]
    fn translates_manual_mode_scale_and_position_to_one_kms_request() {
        let manager = manager();
        let display_id = DisplayId(7);
        let mode = DisplayMode::new(1920, 1080, 60_000).unwrap();
        let request = DisplayConfiguration {
            management_mode: DisplayManagementMode::Manual,
            layout: DisplayLayout {
                placements: vec![DisplayPlacement {
                    display: display_id,
                    enabled: true,
                    position: DisplayPosition::new(-1920, 120),
                    scale: DisplayScale::from_percent(150).unwrap(),
                }],
                primary_display: Some(display_id),
            },
            outputs: vec![DisplayOutputConfiguration {
                display: display_id,
                mode: Some(mode),
                refresh_policy: DisplayRefreshPolicy::Fixed,
            }],
        };

        let translated = manager.translate(request).unwrap();
        assert_eq!(translated.len(), 1);
        assert_eq!(translated[0].0, 42);
        assert_eq!(
            translated[0].1.mode,
            Some(OutputMode::new(1920, 1080, 60_000).unwrap())
        );
        assert_eq!(translated[0].1.position, Some((-1920, 120)));
        assert_eq!(
            translated[0].1.scale,
            Some(OutputScale::Fractional(
                ScaleFactor::from_percent(150).unwrap()
            ))
        );
    }

    #[test]
    fn automatic_layout_only_change_preserves_the_current_refresh_mode() {
        let manager = manager();
        let display_id = DisplayId(7);
        let current_mode = DisplayMode::new(1920, 1080, 120_000).unwrap();
        let request = DisplayConfiguration {
            management_mode: DisplayManagementMode::Automatic,
            layout: DisplayLayout {
                placements: vec![DisplayPlacement {
                    display: display_id,
                    enabled: true,
                    position: DisplayPosition::new(1280, 0),
                    scale: DisplayScale::from_percent(125).unwrap(),
                }],
                primary_display: Some(display_id),
            },
            outputs: vec![DisplayOutputConfiguration {
                display: display_id,
                mode: Some(current_mode),
                refresh_policy: DisplayRefreshPolicy::Automatic,
            }],
        };

        let translated = manager.translate(request).unwrap();
        assert_eq!(
            translated[0].1.mode,
            Some(OutputMode::new(1920, 1080, 120_000).unwrap())
        );
    }

    #[test]
    fn prefer_variable_policy_never_claims_an_unimplemented_vrr_path() {
        let manager = manager();
        let display_id = DisplayId(7);
        let request = DisplayConfiguration {
            management_mode: DisplayManagementMode::Automatic,
            layout: DisplayLayout {
                placements: vec![DisplayPlacement {
                    display: display_id,
                    enabled: true,
                    position: DisplayPosition::new(0, 0),
                    scale: DisplayScale::from_percent(100).unwrap(),
                }],
                primary_display: Some(display_id),
            },
            outputs: vec![DisplayOutputConfiguration {
                display: display_id,
                mode: None,
                refresh_policy: DisplayRefreshPolicy::PreferVariable,
            }],
        };

        let translated = manager.translate(request).unwrap();
        assert_eq!(
            translated[0].1.mode,
            Some(OutputMode::new(1920, 1080, 60_000).unwrap())
        );
    }

    #[test]
    fn rejects_primary_display_changes_until_output_manager_supports_them() {
        let manager = manager();
        let first = DisplayId(7);
        let second = DisplayId(8);
        let mode = DisplayMode::new(1920, 1080, 60_000).unwrap();
        let high_refresh = DisplayMode::new(1920, 1080, 120_000).unwrap();
        let request = DisplayConfiguration {
            management_mode: DisplayManagementMode::Automatic,
            layout: DisplayLayout {
                placements: vec![
                    DisplayPlacement {
                        display: first,
                        enabled: true,
                        position: DisplayPosition::new(0, 0),
                        scale: DisplayScale::from_percent(100).unwrap(),
                    },
                    DisplayPlacement {
                        display: second,
                        enabled: true,
                        position: DisplayPosition::new(1920, 0),
                        scale: DisplayScale::from_percent(100).unwrap(),
                    },
                ],
                primary_display: Some(second),
            },
            outputs: vec![
                DisplayOutputConfiguration {
                    display: first,
                    mode: Some(high_refresh),
                    refresh_policy: DisplayRefreshPolicy::Automatic,
                },
                DisplayOutputConfiguration {
                    display: second,
                    mode: Some(mode),
                    refresh_policy: DisplayRefreshPolicy::Automatic,
                },
            ],
        };

        assert_eq!(
            manager.translate(request),
            Err(DisplayManagerError::ConfigurationRejected)
        );
    }

    #[test]
    fn rejects_enable_disable_until_native_crtc_lifecycle_is_implemented() {
        let manager = manager();
        let display_id = DisplayId(7);
        let second_display_id = DisplayId(8);
        let mode = DisplayMode::new(1920, 1080, 60_000).unwrap();
        let high_refresh = DisplayMode::new(1920, 1080, 120_000).unwrap();
        let request = DisplayConfiguration {
            management_mode: DisplayManagementMode::Manual,
            layout: DisplayLayout {
                placements: vec![
                    DisplayPlacement {
                        display: display_id,
                        enabled: true,
                        position: DisplayPosition::new(0, 0),
                        scale: DisplayScale::from_percent(100).unwrap(),
                    },
                    DisplayPlacement {
                        display: second_display_id,
                        enabled: false,
                        position: DisplayPosition::new(1920, 0),
                        scale: DisplayScale::from_percent(100).unwrap(),
                    },
                ],
                primary_display: Some(display_id),
            },
            outputs: vec![
                DisplayOutputConfiguration {
                    display: display_id,
                    mode: Some(high_refresh),
                    refresh_policy: DisplayRefreshPolicy::Fixed,
                },
                DisplayOutputConfiguration {
                    display: second_display_id,
                    mode: Some(mode),
                    refresh_policy: DisplayRefreshPolicy::Fixed,
                },
            ],
        };

        assert_eq!(
            manager.translate(request),
            Err(DisplayManagerError::ConfigurationRejected)
        );
    }
}
