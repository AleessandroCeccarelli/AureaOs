// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-APIs/aurea-desktop-api/src/display/manager.rs.
use super::*;
    use crate::display::{
        capabilities::DisplayConnector,
        layout::{DisplayPlacement, DisplayPosition, DisplayScale},
    };

    fn output(id: u128) -> DisplayOutputConfiguration {
        DisplayOutputConfiguration {
            display: DisplayId(id),
            mode: Some(DisplayMode::new(1920, 1080, 60_000).unwrap()),
            refresh_policy: DisplayRefreshPolicy::Automatic,
        }
    }

    fn configuration(outputs: Vec<DisplayOutputConfiguration>) -> DisplayConfiguration {
        let placements = outputs
            .iter()
            .map(|output| DisplayPlacement {
                display: output.display,
                enabled: true,
                position: DisplayPosition::new(0, 0),
                scale: DisplayScale::from_percent(100).unwrap(),
            })
            .collect();
        DisplayConfiguration {
            management_mode: DisplayManagementMode::Automatic,
            layout: DisplayLayout {
                placements,
                primary_display: outputs.first().map(|output| output.display),
            },
            outputs,
        }
    }

    #[test]
    fn accepts_four_active_displays_and_disabled_discovered_outputs() {
        let outputs = (1..=(MAX_ACTIVE_DISPLAYS as u128 + 1))
            .map(output)
            .collect();
        let mut config = configuration(outputs);
        config.layout.placements[MAX_ACTIVE_DISPLAYS].enabled = false;
        assert!(config.validate().is_ok());
    }

    #[test]
    fn rejects_a_fifth_active_display() {
        let outputs = (1..=(MAX_ACTIVE_DISPLAYS as u128 + 1))
            .map(output)
            .collect();
        assert_eq!(
            configuration(outputs).validate(),
            Err(DisplayManagerError::TooManyActiveDisplays {
                maximum: MAX_ACTIVE_DISPLAYS,
            })
        );
    }

    #[test]
    fn rejects_duplicate_display_ids() {
        assert_eq!(
            configuration(vec![output(1), output(1)]).validate(),
            Err(DisplayManagerError::DuplicateDisplay)
        );
    }

    #[test]
    fn rejects_duplicate_layout_placements() {
        let mut config = configuration(vec![output(1), output(2)]);
        config.layout.placements[1].display = DisplayId(1);
        assert_eq!(
            config.validate(),
            Err(DisplayManagerError::DuplicateDisplay)
        );
    }

    #[test]
    fn rejects_a_disabled_primary_display() {
        let mut config = configuration(vec![output(1)]);
        config.layout.placements[0].enabled = false;
        assert_eq!(
            config.validate(),
            Err(DisplayManagerError::InvalidPrimaryDisplay)
        );
    }

    #[test]
    fn automatic_mode_may_defer_mode_selection_to_the_policy_engine() {
        let mut config = configuration(vec![output(1)]);
        config.outputs[0].mode = None;
        assert!(config.validate().is_ok());
    }

    #[test]
    fn manual_mode_requires_an_explicit_supported_mode() {
        let mut config = configuration(vec![output(1)]);
        config.management_mode = DisplayManagementMode::Manual;
        config.outputs[0].mode = None;
        assert_eq!(config.validate(), Err(DisplayManagerError::InvalidMode));
    }

    #[test]
    fn capability_descriptors_are_independent_from_compositor_types() {
        let descriptor = DisplayDescriptor {
            id: DisplayId(1),
            name: "DP-1".to_owned(),
            connector: DisplayConnector::DisplayPort,
            connected: true,
            supported_modes: vec![DisplayMode::new(1920, 1080, 60_000).unwrap()],
            current_mode: Some(DisplayMode::new(1920, 1080, 60_000).unwrap()),
            capabilities: Default::default(),
        };
        assert!(!descriptor.supports_variable_refresh());
    }
