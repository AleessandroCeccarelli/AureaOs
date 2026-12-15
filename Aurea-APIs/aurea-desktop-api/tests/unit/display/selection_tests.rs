// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-APIs/aurea-desktop-api/src/display/selection.rs.
use super::*;
    use crate::display::{
        capabilities::{
            DisplayCapabilities, DisplayConnector, DisplayDescriptor, DisplayId,
            VariableRefreshRange,
        },
        modes::DisplayMode,
    };

    fn mode(width: u32, height: u32, refresh: u32) -> DisplayMode {
        DisplayMode::new(width, height, refresh).unwrap()
    }

    fn display(vrr: Option<VariableRefreshRange>) -> DisplayDescriptor {
        DisplayDescriptor {
            id: DisplayId(1),
            name: "eDP-1".to_owned(),
            connector: DisplayConnector::EmbeddedDisplayPort,
            connected: true,
            supported_modes: vec![
                mode(1280, 720, 60_000),
                mode(1920, 1080, 60_000),
                mode(1920, 1080, 120_000),
            ],
            current_mode: Some(mode(1920, 1080, 60_000)),
            capabilities: DisplayCapabilities {
                variable_refresh: vrr,
                ..DisplayCapabilities::default()
            },
        }
    }

    #[test]
    fn automatic_selection_prefers_highest_resolution_and_idle_sixty_hz() {
        let selected = select_display_mode(
            &display(None),
            DisplayManagementMode::Automatic,
            None,
            DisplayRefreshPolicy::Automatic,
            DisplayPolicyContext::default(),
        )
        .unwrap();
        assert_eq!(selected.mode(), mode(1920, 1080, 60_000));
        assert_eq!(selected.refresh_strategy(), ActiveRefreshStrategy::Fixed);
    }

    #[test]
    fn active_animation_can_select_the_highest_supported_refresh() {
        let selected = select_display_mode(
            &display(None),
            DisplayManagementMode::Automatic,
            None,
            DisplayRefreshPolicy::Automatic,
            DisplayPolicyContext {
                animations_active: true,
                ..DisplayPolicyContext::default()
            },
        )
        .unwrap();
        assert_eq!(selected.mode(), mode(1920, 1080, 120_000));
    }

    #[test]
    fn battery_power_prefers_sixty_hz_even_during_animations() {
        let selected = select_display_mode(
            &display(None),
            DisplayManagementMode::Automatic,
            None,
            DisplayRefreshPolicy::Automatic,
            DisplayPolicyContext {
                animations_active: true,
                on_battery: true,
                ..DisplayPolicyContext::default()
            },
        )
        .unwrap();

        assert_eq!(selected.mode(), mode(1920, 1080, 60_000));
    }

    #[test]
    fn idle_policy_uses_lowest_available_refresh_when_sixty_hz_is_absent() {
        let mut descriptor = display(None);
        descriptor.supported_modes = vec![mode(1920, 1080, 75_000), mode(1920, 1080, 120_000)];

        let selected = select_display_mode(
            &descriptor,
            DisplayManagementMode::Automatic,
            None,
            DisplayRefreshPolicy::Automatic,
            DisplayPolicyContext::default(),
        )
        .unwrap();

        assert_eq!(selected.mode(), mode(1920, 1080, 75_000));
    }

    #[test]
    fn measured_frame_cadence_selects_the_lowest_mode_that_can_cover_it() {
        let selected = select_display_mode(
            &display(None),
            DisplayManagementMode::Automatic,
            None,
            DisplayRefreshPolicy::Automatic,
            DisplayPolicyContext {
                frame_cadence_millihz: Some(90_000),
                ..DisplayPolicyContext::default()
            },
        )
        .unwrap();
        assert_eq!(selected.mode(), mode(1920, 1080, 120_000));
    }

    #[test]
    fn manual_mode_requires_an_exact_supported_mode() {
        assert_eq!(
            select_display_mode(
                &display(None),
                DisplayManagementMode::Manual,
                None,
                DisplayRefreshPolicy::Fixed,
                DisplayPolicyContext::default(),
            ),
            Err(DisplayModeSelectionError::ManualModeRequired)
        );
        assert_eq!(
            select_display_mode(
                &display(None),
                DisplayManagementMode::Manual,
                Some(mode(2560, 1440, 60_000)),
                DisplayRefreshPolicy::Fixed,
                DisplayPolicyContext::default(),
            ),
            Err(DisplayModeSelectionError::RequestedModeUnavailable)
        );
    }

    #[test]
    fn automatic_and_preferred_variable_refresh_require_a_verified_range() {
        let selected = select_display_mode(
            &display(Some(VariableRefreshRange::new(48_000, 120_000).unwrap())),
            DisplayManagementMode::Automatic,
            None,
            DisplayRefreshPolicy::Automatic,
            DisplayPolicyContext::default(),
        )
        .unwrap();
        assert_eq!(selected.mode(), mode(1920, 1080, 120_000));
        assert_eq!(selected.refresh_strategy(), ActiveRefreshStrategy::Variable);

        let preferred = select_display_mode(
            &display(Some(VariableRefreshRange::new(48_000, 120_000).unwrap())),
            DisplayManagementMode::Automatic,
            None,
            DisplayRefreshPolicy::PreferVariable,
            DisplayPolicyContext::default(),
        )
        .unwrap();
        assert_eq!(
            preferred.refresh_strategy(),
            ActiveRefreshStrategy::Variable
        );

        let fallback = select_display_mode(
            &display(None),
            DisplayManagementMode::Automatic,
            None,
            DisplayRefreshPolicy::PreferVariable,
            DisplayPolicyContext::default(),
        )
        .unwrap();
        assert_eq!(fallback.refresh_strategy(), ActiveRefreshStrategy::Fixed);
    }

    #[test]
    fn vrr_is_not_selected_when_the_chosen_mode_cannot_cover_its_verified_range() {
        let mut descriptor = display(Some(VariableRefreshRange::new(48_000, 144_000).unwrap()));
        descriptor.supported_modes.pop();
        let selected = select_display_mode(
            &descriptor,
            DisplayManagementMode::Manual,
            Some(mode(1920, 1080, 60_000)),
            DisplayRefreshPolicy::PreferVariable,
            DisplayPolicyContext::default(),
        )
        .unwrap();
        assert_eq!(selected.refresh_strategy(), ActiveRefreshStrategy::Fixed);
    }

    #[test]
    fn no_mode_is_selected_when_the_provider_reports_none() {
        let mut descriptor = display(None);
        descriptor.supported_modes.clear();
        assert_eq!(
            select_display_mode(
                &descriptor,
                DisplayManagementMode::Automatic,
                None,
                DisplayRefreshPolicy::Automatic,
                DisplayPolicyContext::default(),
            ),
            Err(DisplayModeSelectionError::NoSupportedModes)
        );
    }
