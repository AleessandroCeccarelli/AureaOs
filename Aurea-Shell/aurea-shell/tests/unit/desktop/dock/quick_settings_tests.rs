// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-Shell/aurea-shell/src/desktop/dock/quick_settings.rs.
use super::{QuickSetting, QuickSettings};

    #[test]
    fn essential_system_controls_open_their_own_panel_focus() {
        let mut settings = QuickSettings::default();
        settings.open_for(QuickSetting::Audio);
        assert!(settings.is_open());
        assert_eq!(settings.focused_setting(), Some(QuickSetting::Audio));

        settings.open_for(QuickSetting::Network);
        assert_eq!(settings.focused_setting(), Some(QuickSetting::Network));

        settings.open_for(QuickSetting::Bluetooth);
        assert_eq!(settings.focused_setting(), Some(QuickSetting::Bluetooth));
    }

    #[test]
    fn toggling_the_current_control_closes_the_panel() {
        let mut settings = QuickSettings::default();
        settings.toggle_for(QuickSetting::Audio);
        assert!(settings.is_open());
        settings.toggle_for(QuickSetting::Audio);
        assert!(!settings.is_open());
        assert_eq!(settings.focused_setting(), None);
    }

    #[test]
    fn selecting_another_control_keeps_the_panel_open_and_changes_focus() {
        let mut settings = QuickSettings::default();
        settings.toggle_for(QuickSetting::Network);
        settings.toggle_for(QuickSetting::Bluetooth);
        assert!(settings.is_open());
        assert_eq!(settings.focused_setting(), Some(QuickSetting::Bluetooth));
    }
