// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-Platform/aurea-compositor/src/server/display_manager.rs.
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
