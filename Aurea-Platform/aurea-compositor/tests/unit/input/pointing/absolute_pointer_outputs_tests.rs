// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-Platform/aurea-compositor/src/input/pointing/absolute_pointer_outputs.rs.
use super::*;
    const DEVICE: InputDeviceId = InputDeviceId(19);
    const FIRST: OutputId = 10;
    const SECOND: OutputId = 20;

    #[test]
    fn defaults_only_when_one_output_is_enabled() {
        let map = AbsolutePointerOutputMap::new();
        assert_eq!(map.resolve(DEVICE, [FIRST]), Some(FIRST));
        assert_eq!(map.resolve(DEVICE, [FIRST, SECOND]), None);
        assert_eq!(map.resolve(DEVICE, []), None);
    }
    #[test]
    fn explicit_mapping_and_stale_output_are_safe() {
        let mut map = AbsolutePointerOutputMap::new();
        map.assign(DEVICE, SECOND);
        assert_eq!(map.resolve(DEVICE, [FIRST, SECOND]), Some(SECOND));
        map.remove_output(SECOND);
        assert_eq!(map.resolve(DEVICE, [FIRST]), None);
        map.assign(DEVICE, FIRST);
        assert_eq!(map.resolve(DEVICE, [FIRST]), Some(FIRST));
    }
    #[test]
    fn unassign_and_disconnect_clear_mapping() {
        let mut map = AbsolutePointerOutputMap::new();
        map.assign(DEVICE, SECOND);
        assert!(map.unassign(DEVICE));
        assert_eq!(map.resolve(DEVICE, [FIRST]), Some(FIRST));
        map.assign(DEVICE, SECOND);
        map.remove_device(DEVICE);
        assert_eq!(map.resolve(DEVICE, [FIRST]), Some(FIRST));
    }
