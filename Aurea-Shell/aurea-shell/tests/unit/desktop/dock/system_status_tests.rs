// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-Shell/aurea-shell/src/desktop/dock/system_status.rs.
use super::{
        AudioStatus, BluetoothStatus, NetworkStatus, SystemService, SystemServiceKind, SystemStatus,
    };

    fn service(id: &str, kind: SystemServiceKind) -> SystemService {
        SystemService {
            id: id.to_owned(),
            name: id.to_owned(),
            kind,
        }
    }

    #[test]
    fn essential_status_is_independent_from_additional_service_overflow() {
        let mut status = SystemStatus::default();
        status.set_audio(AudioStatus {
            muted: false,
            volume_percent: 140,
            output_name: Some("Speakers".into()),
        });
        status.set_network(NetworkStatus::Wireless {
            signal_percent: 140,
        });
        status.set_bluetooth(BluetoothStatus {
            available: true,
            enabled: true,
            connected_devices: 2,
        });
        status.set_additional_services(vec![
            service("usb:1", SystemServiceKind::Usb),
            service("printer:1", SystemServiceKind::Printer),
            service("storage:1", SystemServiceKind::RemovableStorage),
        ]);

        assert_eq!(status.audio().volume_percent, 100);
        assert_eq!(
            status.network(),
            NetworkStatus::Wireless {
                signal_percent: 100
            }
        );
        assert_eq!(status.bluetooth().connected_devices, 2);
        let groups = status.additional_service_groups(1);
        assert_eq!(groups.visible.len(), 1);
        assert_eq!(groups.overflow.len(), 2);
        assert_eq!(groups.overflow[0].kind, SystemServiceKind::Printer);
    }

    #[test]
    fn unavailable_and_disconnected_network_states_remain_distinct() {
        let mut status = SystemStatus::default();
        assert_eq!(status.network(), NetworkStatus::Unavailable);
        status.set_network(NetworkStatus::Disconnected);
        assert_eq!(status.network(), NetworkStatus::Disconnected);
    }

    #[test]
    fn disabled_bluetooth_does_not_report_connected_devices() {
        let mut status = SystemStatus::default();
        status.set_bluetooth(BluetoothStatus {
            available: true,
            enabled: false,
            connected_devices: 4,
        });
        assert_eq!(status.bluetooth().connected_devices, 0);
    }

    #[test]
    fn wireless_signal_is_bucketed_for_distinct_dock_glyphs() {
        let mut status = SystemStatus::default();
        for (percent, expected) in [
            (0, super::WirelessSignalLevel::None),
            (10, super::WirelessSignalLevel::Weak),
            (40, super::WirelessSignalLevel::Medium),
            (70, super::WirelessSignalLevel::Good),
            (95, super::WirelessSignalLevel::Full),
        ] {
            status.set_network(NetworkStatus::Wireless {
                signal_percent: percent,
            });
            assert_eq!(status.wireless_signal_level(), expected);
        }
    }

    #[test]
    fn bluetooth_activity_cannot_remain_active_when_radio_is_disabled() {
        let mut status = SystemStatus::default();
        status.set_bluetooth(BluetoothStatus {
            available: true,
            enabled: true,
            connected_devices: 0,
        });
        status.set_bluetooth_activity(super::BluetoothActivity::Discovering);
        assert_eq!(
            status.bluetooth_activity(),
            super::BluetoothActivity::Discovering
        );

        status.set_bluetooth(BluetoothStatus {
            available: true,
            enabled: false,
            connected_devices: 0,
        });
        assert_eq!(status.bluetooth_activity(), super::BluetoothActivity::Idle);
    }

    #[test]
    fn additional_services_are_deduplicated_and_never_consume_essential_slots() {
        let mut status = SystemStatus::default();
        status.set_additional_services(vec![
            service("usb:1", SystemServiceKind::Usb),
            service("usb:1", SystemServiceKind::Usb),
            service("printer:1", SystemServiceKind::Printer),
        ]);
        assert_eq!(status.additional_services().len(), 2);
        let groups = status.additional_service_groups(0);
        assert!(groups.visible.is_empty());
        assert_eq!(groups.overflow.len(), 2);
    }
