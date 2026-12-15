// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-APIs/aurea-desktop-api/src/input/touchpad.rs.
use super::{
        TouchpadAccelerationProfile, TouchpadApplyReport, TouchpadClickMethod,
        TouchpadSendEventsMode, TouchpadSettingStatus, TouchpadSettings, TouchpadTapButtonMap,
    };

    #[test]
    fn defaults_enable_common_touchpad_behaviors() {
        let settings = TouchpadSettings::default();
        assert!(settings.tap_to_click());
        assert!(settings.two_finger_scroll());
        assert!(!settings.edge_scrolling());
        assert!(!settings.natural_scrolling());
        assert!(settings.disable_while_typing());
        assert!(!settings.disable_while_trackpointing());
        assert!(settings.tap_and_drag());
        assert!(!settings.tap_drag_lock());
        assert_eq!(settings.click_method(), TouchpadClickMethod::DeviceDefault);
        assert_eq!(
            settings.tap_button_map(),
            TouchpadTapButtonMap::LeftRightMiddle
        );
        assert_eq!(settings.pointer_speed_percent(), 0);
        assert_eq!(
            settings.acceleration_profile(),
            TouchpadAccelerationProfile::DeviceDefault
        );
        assert_eq!(settings.send_events_mode(), TouchpadSendEventsMode::Enabled);
    }

    #[test]
    fn advanced_preferences_are_bounded_and_select_one_scroll_mode() {
        let settings = TouchpadSettings::default()
            .with_edge_scrolling(true)
            .with_tap_drag_lock(true)
            .with_disable_while_trackpointing(true)
            .with_left_handed(true)
            .with_middle_button_emulation(true)
            .with_pointer_speed_percent(120)
            .with_click_method(TouchpadClickMethod::ButtonAreas)
            .with_tap_button_map(TouchpadTapButtonMap::LeftMiddleRight)
            .with_send_events_mode(TouchpadSendEventsMode::DisabledOnExternalMouse)
            .with_acceleration_profile(TouchpadAccelerationProfile::Flat);
        assert!(settings.edge_scrolling());
        assert!(!settings.two_finger_scroll());
        assert!(settings.tap_drag_lock());
        assert!(settings.disable_while_trackpointing());
        assert!(settings.left_handed());
        assert!(settings.middle_button_emulation());
        assert_eq!(settings.pointer_speed_percent(), 100);
        assert_eq!(settings.click_method(), TouchpadClickMethod::ButtonAreas);
        assert_eq!(
            settings.tap_button_map(),
            TouchpadTapButtonMap::LeftMiddleRight
        );
        assert_eq!(
            settings.send_events_mode(),
            TouchpadSendEventsMode::DisabledOnExternalMouse
        );
        assert_eq!(
            settings.acceleration_profile(),
            TouchpadAccelerationProfile::Flat
        );
    }

    fn report(status: TouchpadSettingStatus) -> TouchpadApplyReport {
        TouchpadApplyReport {
            tap_to_click: status,
            tap_and_drag: status,
            tap_drag_lock: status,
            tap_button_map: status,
            two_finger_scroll: status,
            edge_scrolling: status,
            scroll_method: status,
            natural_scrolling: status,
            disable_while_typing: status,
            disable_while_trackpointing: status,
            click_method: status,
            left_handed: status,
            middle_button_emulation: status,
            pointer_speed: status,
            acceleration_profile: status,
            send_events_mode: status,
        }
    }

    #[test]
    fn not_requested_settings_are_satisfied_without_hiding_failures() {
        let mut result = report(TouchpadSettingStatus::NotRequested);
        assert!(result.all_applied());
        assert!(!result.has_failures());

        result.pointer_speed = TouchpadSettingStatus::Unsupported;
        assert!(!result.all_applied());
        assert!(!result.has_failures());

        result.pointer_speed = TouchpadSettingStatus::Failed;
        assert!(!result.all_applied());
        assert!(result.has_failures());
    }

    #[test]
    fn failed_scroll_mode_selection_is_not_hidden_by_inactive_scroll_toggles() {
        let mut result = report(TouchpadSettingStatus::NotRequested);
        result.scroll_method = TouchpadSettingStatus::Failed;
        assert!(!result.all_applied());
        assert!(result.has_failures());
    }

    #[test]
    fn unsupported_settings_are_not_application_failures() {
        let mut result = report(TouchpadSettingStatus::Applied);
        result.two_finger_scroll = TouchpadSettingStatus::Unsupported;
        assert!(!result.has_failures());
        assert!(!result.all_applied());
    }

    #[test]
    fn failed_setting_is_detected_for_retry() {
        let mut result = report(TouchpadSettingStatus::Applied);
        result.tap_to_click = TouchpadSettingStatus::Failed;
        assert!(result.has_failures());
    }
