// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-Platform/aurea-compositor/src/input/pointing/touchpad.rs.
use super::exposes_touchpad_configuration;

    #[test]
    fn recognizes_scroll_only_touchpads() {
        assert!(exposes_touchpad_configuration(
            false, false, false, true, false
        ));
    }

    #[test]
    fn recognizes_each_other_touchpad_capability_independently() {
        assert!(exposes_touchpad_configuration(
            true, false, false, false, false
        ));
        assert!(exposes_touchpad_configuration(
            false, true, false, false, false
        ));
        assert!(exposes_touchpad_configuration(
            false, false, true, false, false
        ));
        assert!(exposes_touchpad_configuration(
            false, false, false, false, true
        ));
    }

    #[test]
    fn rejects_devices_without_touchpad_specific_configuration() {
        assert!(!exposes_touchpad_configuration(
            false, false, false, false, false
        ));
    }
