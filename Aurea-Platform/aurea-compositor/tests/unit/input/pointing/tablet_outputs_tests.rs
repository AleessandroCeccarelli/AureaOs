// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-Platform/aurea-compositor/src/input/pointing/tablet_outputs.rs.
use super::*;

    const DEVICE: InputDeviceId = InputDeviceId(11);
    const FIRST: OutputId = 101;
    const SECOND: OutputId = 202;

    #[test]
    fn defaults_to_all_enabled_outputs() {
        let map = TabletOutputMap::new();
        assert_eq!(
            map.resolve(DEVICE, [FIRST, SECOND]),
            Some(TabletOutputTarget::All)
        );
    }

    #[test]
    fn explicit_output_mapping_is_respected() {
        let mut map = TabletOutputMap::new();
        map.assign(DEVICE, TabletOutputTarget::Output(SECOND));

        assert_eq!(
            map.resolve(DEVICE, [FIRST, SECOND]),
            Some(TabletOutputTarget::Output(SECOND))
        );
    }

    #[test]
    fn unavailable_output_mapping_is_not_redirected() {
        let mut map = TabletOutputMap::new();
        map.assign(DEVICE, TabletOutputTarget::Output(SECOND));

        assert_eq!(map.resolve(DEVICE, [FIRST]), None);
    }

    #[test]
    fn all_mode_requires_at_least_one_enabled_output() {
        let mut map = TabletOutputMap::new();
        map.assign(DEVICE, TabletOutputTarget::All);

        assert_eq!(map.resolve(DEVICE, []), None);
    }

    #[test]
    fn unassign_and_device_removal_restore_default_behavior() {
        let mut map = TabletOutputMap::new();
        map.assign(DEVICE, TabletOutputTarget::Output(SECOND));

        assert!(map.unassign(DEVICE));
        assert_eq!(
            map.resolve(DEVICE, [FIRST, SECOND]),
            Some(TabletOutputTarget::All)
        );
        assert!(!map.unassign(DEVICE));

        map.assign(DEVICE, TabletOutputTarget::Output(SECOND));
        map.remove_device(DEVICE);
        assert_eq!(
            map.resolve(DEVICE, [FIRST, SECOND]),
            Some(TabletOutputTarget::All)
        );
    }

    #[test]
    fn removing_output_blocks_rerouting_until_explicit_action() {
        let mut map = TabletOutputMap::new();
        map.assign(DEVICE, TabletOutputTarget::Output(SECOND));
        map.remove_output(SECOND);

        assert_eq!(map.resolve(DEVICE, [FIRST]), None);

        map.assign(DEVICE, TabletOutputTarget::Output(FIRST));
        assert_eq!(
            map.resolve(DEVICE, [FIRST]),
            Some(TabletOutputTarget::Output(FIRST))
        );

        map.remove_output(FIRST);
        assert_eq!(map.resolve(DEVICE, [SECOND]), None);

        assert!(map.unassign(DEVICE));
        assert_eq!(map.resolve(DEVICE, [SECOND]), Some(TabletOutputTarget::All));
    }

    #[test]
    fn removing_output_preserves_other_assignments() {
        let mut map = TabletOutputMap::new();
        let other_device = InputDeviceId(12);
        map.assign(DEVICE, TabletOutputTarget::Output(SECOND));
        map.assign(other_device, TabletOutputTarget::Output(FIRST));

        map.remove_output(SECOND);

        assert_eq!(map.resolve(DEVICE, [FIRST]), None);
        assert_eq!(
            map.resolve(other_device, [FIRST]),
            Some(TabletOutputTarget::Output(FIRST))
        );
    }
