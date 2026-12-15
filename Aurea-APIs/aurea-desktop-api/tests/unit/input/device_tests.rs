// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-APIs/aurea-desktop-api/src/input/device.rs.
use super::{InputDeviceCapabilities, StandardInputCapability, TouchpadCapabilities};

    #[test]
    fn capability_snapshots_deduplicate_verified_features() {
        let capabilities = InputDeviceCapabilities::new([
            StandardInputCapability::PointerMotion,
            StandardInputCapability::PointerButtons,
            StandardInputCapability::PointerMotion,
        ]);

        assert!(capabilities.supports(StandardInputCapability::PointerMotion));
        assert_eq!(capabilities.iter().count(), 2);
        assert!(!capabilities.supports(StandardInputCapability::Keyboard));
        assert!(capabilities.touchpad().is_none());
    }

    #[test]
    fn detailed_touchpad_capabilities_are_optional_and_preserved() {
        let details = TouchpadCapabilities {
            max_tap_fingers: 3,
            two_finger_scroll: true,
            natural_scrolling: true,
            gestures: true,
            ..TouchpadCapabilities::default()
        };
        let capabilities = InputDeviceCapabilities::default().with_touchpad(details.clone());
        assert_eq!(capabilities.touchpad(), Some(&details));
    }
