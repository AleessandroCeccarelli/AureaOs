// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-APIs/aurea-desktop-api/src/input/desktop_pointer_behavior.rs.
use super::*;

    #[test]
    fn defaults_to_400_milliseconds() {
        assert_eq!(
            DesktopPointerBehaviorSettings::default().double_click_interval_ms(),
            400
        );
    }

    #[test]
    fn clamps_double_click_interval() {
        assert_eq!(
            DesktopPointerBehaviorSettings::new(1).double_click_interval_ms(),
            150
        );
        assert_eq!(
            DesktopPointerBehaviorSettings::new(5_000).double_click_interval_ms(),
            1_000
        );
    }

    #[test]
    fn controller_delivers_global_settings() {
        let (controller, receiver) = desktop_pointer_behavior_channel();
        let settings = DesktopPointerBehaviorSettings::new(650);
        controller.set(settings).unwrap();
        assert_eq!(receiver.try_recv().unwrap().settings, settings);
    }
