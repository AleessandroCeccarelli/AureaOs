// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from components/aurea-human-interfaces/src/symbols.rs.
use super::{SymbolName, SymbolVariant};

    #[test]
    fn semantic_names_resolve_to_linux_friendly_fluent_paths() {
        let printer = SymbolName::Printer.source(SymbolVariant::Regular);
        assert_eq!(
            printer.source_path,
            "Print/SVG/ic_fluent_print_24_regular.svg"
        );

        let bluetooth = SymbolName::Bluetooth.source(SymbolVariant::Filled);
        assert_eq!(
            bluetooth.source_path,
            "Bluetooth/SVG/ic_fluent_bluetooth_24_filled.svg"
        );
    }

    #[test]
    fn system_settings_uses_the_retained_fluent_settings_symbol() {
        let regular = SymbolName::PreferencesSystem.source(SymbolVariant::Regular);
        let filled = SymbolName::PreferencesSystem.source(SymbolVariant::Filled);
        assert_eq!(
            regular.source_path,
            "Settings/SVG/ic_fluent_settings_24_regular.svg"
        );
        assert_eq!(
            filled.source_path,
            "Settings/SVG/ic_fluent_settings_24_filled.svg"
        );
    }

    #[test]
    fn power_actions_resolve_to_retained_fluent_symbols() {
        assert_eq!(
            SymbolName::SystemShutdown
                .source(SymbolVariant::Regular)
                .source_path,
            "Power/SVG/ic_fluent_power_24_regular.svg"
        );
        assert_eq!(
            SymbolName::SystemRestart
                .source(SymbolVariant::Regular)
                .source_path,
            "Arrow Clockwise/SVG/ic_fluent_arrow_clockwise_24_regular.svg"
        );
        assert_eq!(
            SymbolName::SystemSuspend
                .source(SymbolVariant::Regular)
                .source_path,
            "Power/SVG/ic_fluent_power_24_regular.svg"
        );
    }

    #[test]
    fn dock_audio_and_network_symbols_resolve_to_retained_fluent_assets() {
        assert_eq!(
            SymbolName::AudioVolume
                .source(SymbolVariant::Regular)
                .source_path,
            "Speaker 2/SVG/ic_fluent_speaker_2_24_regular.svg"
        );
        assert_eq!(
            SymbolName::AudioVolumeMute
                .source(SymbolVariant::Filled)
                .source_path,
            "Speaker Mute/SVG/ic_fluent_speaker_mute_24_filled.svg"
        );
        assert_eq!(
            SymbolName::NetworkWireless
                .source(SymbolVariant::Regular)
                .source_path,
            "WiFi 2/SVG/ic_fluent_wifi_2_24_regular.svg"
        );
    }

    #[test]
    fn bluetooth_discovery_uses_the_dedicated_fluent_searching_symbol() {
        assert_eq!(
            SymbolName::BluetoothSearching
                .source(SymbolVariant::Regular)
                .source_path,
            "Bluetooth Searching/SVG/ic_fluent_bluetooth_searching_24_regular.svg"
        );
        assert_eq!(
            SymbolName::BluetoothSearching
                .source(SymbolVariant::Filled)
                .source_path,
            "Bluetooth Searching/SVG/ic_fluent_bluetooth_searching_24_filled.svg"
        );
    }

    #[test]
    fn variants_share_the_same_semantic_name() {
        let regular = SymbolName::Folder.source(SymbolVariant::Regular);
        let filled = SymbolName::Folder.source(SymbolVariant::Filled);
        assert_ne!(regular.source_path, filled.source_path);
    }
