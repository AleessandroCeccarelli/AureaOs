// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-Shell/aurea-shell/src/desktop/system_settings.rs.
use super::*;

    #[test]
    fn language_picker_uses_the_shared_supported_locale_registry() {
        let mut settings = SystemSettings::default();
        settings.set_locale(Locale::EnglishUnitedStates);
        assert_eq!(SystemSettings::supported_locales().len(), 7);
        assert_eq!(settings.locale_display_name(), "English (United States)");
        assert_eq!(settings.locale_flag_asset_name(), "us");
    }

    #[test]
    fn every_settings_category_round_trips_through_the_desktop_api() {
        for category in [
            SettingsCategory::General,
            SettingsCategory::Appearance,
            SettingsCategory::DisplayVideo,
            SettingsCategory::Network,
            SettingsCategory::BluetoothDevices,
            SettingsCategory::Sound,
            SettingsCategory::Power,
            SettingsCategory::Keyboard,
            SettingsCategory::Pointing,
            SettingsCategory::WindowManagement,
            SettingsCategory::PrivacySecurity,
            SettingsCategory::Accessibility,
            SettingsCategory::About,
        ] {
            assert_eq!(
                SettingsCategory::from_api_section(category.api_section()),
                category
            );
        }
    }

    #[test]
    fn changing_locale_does_not_change_the_selected_settings_category() {
        let mut settings = SystemSettings::default();
        settings.open_category(SettingsCategory::Keyboard);
        settings.set_locale(Locale::Italian);
        assert_eq!(settings.locale(), Locale::Italian);
        assert_eq!(settings.category(), SettingsCategory::Keyboard);
    }
