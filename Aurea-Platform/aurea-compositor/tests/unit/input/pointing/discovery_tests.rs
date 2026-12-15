// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-Platform/aurea-compositor/src/input/pointing/discovery.rs.
use super::{has_pointer_side_buttons, stable_device_id, stable_hardware_identity_from_parts};

    #[test]
    fn recognizes_each_standard_auxiliary_or_navigation_button() {
        for expected in [0x113, 0x114, 0x115, 0x116] {
            assert!(has_pointer_side_buttons(|code| code == expected));
        }
    }

    #[test]
    fn does_not_report_side_buttons_when_none_are_present() {
        assert!(!has_pointer_side_buttons(|_| false));
    }

    #[test]
    fn hardware_identity_ignores_event_number_but_tracks_physical_path() {
        let first = stable_hardware_identity_from_parts(
            0x06cb,
            0x00f9,
            b"/sys/devices/platform/i2c-ELAN/input",
        );
        let reconnected = stable_hardware_identity_from_parts(
            0x06cb,
            0x00f9,
            b"/sys/devices/platform/i2c-ELAN/input",
        );
        let other_port = stable_hardware_identity_from_parts(
            0x06cb,
            0x00f9,
            b"/sys/devices/platform/i2c-ELAN/input-other",
        );
        assert_eq!(first, reconnected);
        assert_ne!(first, other_port);
        assert!(!first.contains("event"));
    }

    #[test]
    fn device_id_is_stable_for_the_same_sysname() {
        let first = stable_device_id("event4");
        let second = stable_device_id("event4");
        assert_eq!(first, second);
    }

    #[test]
    fn different_sysnames_produce_different_device_ids() {
        assert_ne!(stable_device_id("event4"), stable_device_id("event5"));
    }
