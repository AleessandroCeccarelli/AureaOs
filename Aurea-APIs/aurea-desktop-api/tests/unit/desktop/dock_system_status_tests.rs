// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-APIs/aurea-desktop-api/src/desktop/dock_system_status.rs.
use super::*;

    #[test]
    fn publication_normalizes_values_and_advances_revision_only_on_change() {
        let controller = DockSystemStatusController::new();
        let snapshot = DockSystemStatusSnapshot {
            audio: DockAudioSnapshot {
                muted: false,
                volume_percent: 150,
                output_name: None,
            },
            network: DockNetworkState::Wireless {
                signal_percent: 180,
            },
            bluetooth: DockBluetoothSnapshot {
                available: true,
                enabled: false,
                connected_devices: 3,
                activity: DockBluetoothActivity::Pairing,
            },
            ..DockSystemStatusSnapshot::default()
        };
        assert!(controller.publish(snapshot));
        let (revision, current) = controller.snapshot();
        assert_eq!(revision, 1);
        assert_eq!(current.audio.volume_percent, 100);
        assert_eq!(
            current.network,
            DockNetworkState::Wireless {
                signal_percent: 100
            }
        );
        assert_eq!(current.bluetooth.connected_devices, 0);
        assert_eq!(current.bluetooth.activity, DockBluetoothActivity::Idle);
        assert!(!controller.publish(current));
        assert_eq!(controller.snapshot().0, 1);
    }

    #[test]
    fn additional_services_are_deduplicated_without_losing_distinct_devices() {
        let controller = DockSystemStatusController::new();
        controller.publish(DockSystemStatusSnapshot {
            additional_services: vec![
                DockServiceSnapshot {
                    id: "usb:1".into(),
                    name: "USB".into(),
                    kind: DockServiceKind::Usb,
                },
                DockServiceSnapshot {
                    id: "usb:1".into(),
                    name: "Duplicate".into(),
                    kind: DockServiceKind::Usb,
                },
                DockServiceSnapshot {
                    id: "printer:1".into(),
                    name: "Printer".into(),
                    kind: DockServiceKind::Printer,
                },
            ],
            ..DockSystemStatusSnapshot::default()
        });
        let (_, current) = controller.snapshot();
        assert_eq!(current.additional_services.len(), 2);
        assert_eq!(current.additional_services[0].name, "USB");
        assert_eq!(current.additional_services[1].name, "Printer");
    }
