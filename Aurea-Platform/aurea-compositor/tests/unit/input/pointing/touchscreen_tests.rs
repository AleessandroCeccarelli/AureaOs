// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-Platform/aurea-compositor/src/input/pointing/touchscreen.rs.
use super::*;

    const DEVICE: InputDeviceId = InputDeviceId(7);
    const FIRST_OUTPUT: OutputId = 101;
    const SECOND_OUTPUT: OutputId = 202;

    #[test]
    fn automatically_routes_only_when_one_output_is_enabled() {
        let mapping = TouchscreenOutputMap::new();

        assert_eq!(mapping.resolve(DEVICE, [FIRST_OUTPUT]), Some(FIRST_OUTPUT));
        assert_eq!(mapping.resolve(DEVICE, [FIRST_OUTPUT, SECOND_OUTPUT]), None);
        assert_eq!(mapping.resolve(DEVICE, []), None);
    }

    #[test]
    fn explicit_assignment_selects_its_output() {
        let mut mapping = TouchscreenOutputMap::new();
        mapping.assign(DEVICE, SECOND_OUTPUT);

        assert_eq!(
            mapping.resolve(DEVICE, [FIRST_OUTPUT, SECOND_OUTPUT]),
            Some(SECOND_OUTPUT)
        );
    }

    #[test]
    fn stale_assignment_is_not_redirected_to_another_monitor() {
        let mut mapping = TouchscreenOutputMap::new();
        mapping.assign(DEVICE, SECOND_OUTPUT);

        assert_eq!(mapping.resolve(DEVICE, [FIRST_OUTPUT]), None);
    }

    #[test]
    fn removing_output_blocks_automatic_rerouting_until_reassigned() {
        let mut mapping = TouchscreenOutputMap::new();
        mapping.assign(DEVICE, SECOND_OUTPUT);
        mapping.remove_output(SECOND_OUTPUT);

        assert_eq!(mapping.resolve(DEVICE, [FIRST_OUTPUT]), None);

        mapping.assign(DEVICE, FIRST_OUTPUT);
        mapping.remove_device(DEVICE);

        assert_eq!(mapping.resolve(DEVICE, [FIRST_OUTPUT, SECOND_OUTPUT]), None);
    }

    #[test]
    fn unassign_reports_whether_a_mapping_existed() {
        let mut mapping = TouchscreenOutputMap::new();
        mapping.assign(DEVICE, FIRST_OUTPUT);

        assert!(mapping.unassign(DEVICE));
        assert!(!mapping.unassign(DEVICE));
    }
