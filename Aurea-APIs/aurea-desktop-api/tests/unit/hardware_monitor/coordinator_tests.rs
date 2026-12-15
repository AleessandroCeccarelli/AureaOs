// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-APIs/aurea-desktop-api/src/hardware_monitor/coordinator.rs.
use super::{
        HardwareConnectionState, HardwareDeviceId, HardwareDeviceKind, HardwareDeviceRecord,
        HardwareDeviceState, HardwareMonitorCoordinator, HardwareMonitorModule,
    };

    fn keyboard(id: &str, state: HardwareDeviceState) -> HardwareDeviceRecord {
        HardwareDeviceRecord {
            id: HardwareDeviceId::new(id).expect("test identifier must be valid"),
            kind: HardwareDeviceKind::Keyboard,
            name: "Keyboard".to_owned(),
            connection: HardwareConnectionState::Connected,
            state,
        }
    }

    #[test]
    fn disconnected_device_remains_in_inventory_for_reconnection() {
        let mut coordinator = HardwareMonitorCoordinator::new();
        let id = HardwareDeviceId::new("usb:keyboard-1").unwrap();

        coordinator.upsert_device(keyboard("usb:keyboard-1", HardwareDeviceState::Ready));
        assert!(coordinator.disconnect_device(&id));

        let snapshot = coordinator.snapshot();
        assert_eq!(snapshot.devices.len(), 1);
        assert_eq!(
            snapshot.devices[0].connection,
            HardwareConnectionState::Disconnected
        );
        assert!(coordinator.connected_devices().is_empty());
        assert!(!coordinator.is_device_connected(&id));

        assert!(coordinator.set_connection_state(&id, HardwareConnectionState::Connected));
        assert!(coordinator.is_device_connected(&id));
        assert_eq!(coordinator.connected_devices().len(), 1);
    }

    #[test]
    fn connection_and_operational_state_are_independent() {
        let mut coordinator = HardwareMonitorCoordinator::new();
        let id = HardwareDeviceId::new("usb:keyboard-1").unwrap();
        coordinator.upsert_device(keyboard("usb:keyboard-1", HardwareDeviceState::Ready));

        assert!(coordinator.is_device_connected(&id));
        assert!(coordinator.set_device_state(&id, HardwareDeviceState::Unavailable));
        assert!(coordinator.is_device_connected(&id));
    }

    #[test]
    fn unchanged_updates_do_not_advance_revision() {
        let mut coordinator = HardwareMonitorCoordinator::new();
        let record = keyboard("usb:keyboard-1", HardwareDeviceState::Ready);

        assert!(coordinator.upsert_device(record.clone()));
        assert!(!coordinator.upsert_device(record));
        assert_eq!(coordinator.snapshot().revision, 1);
    }

    #[test]
    fn unknown_devices_cannot_be_updated() {
        let mut coordinator = HardwareMonitorCoordinator::new();
        let id = HardwareDeviceId::new("unknown").unwrap();

        assert!(!coordinator.set_device_state(&id, HardwareDeviceState::Ready));
        assert_eq!(coordinator.snapshot().revision, 0);
    }

    #[test]
    fn only_initial_hardware_modules_are_registered() {
        let coordinator = HardwareMonitorCoordinator::new();
        assert_eq!(
            coordinator.snapshot().modules,
            vec![
                HardwareMonitorModule::Keyboard,
                HardwareMonitorModule::Mouse,
                HardwareMonitorModule::Monitor,
            ]
        );
    }

    #[test]
    fn module_registration_is_idempotent_and_keeps_inventory_separate() {
        let mut coordinator = HardwareMonitorCoordinator::new();
        assert!(!coordinator.register_module(HardwareMonitorModule::Mouse));
        assert!(coordinator.unregister_module(HardwareMonitorModule::Mouse));
        assert!(
            !coordinator
                .snapshot()
                .modules
                .contains(&HardwareMonitorModule::Mouse)
        );
        assert!(coordinator.register_module(HardwareMonitorModule::Mouse));
    }

    #[test]
    fn empty_device_identifiers_are_rejected() {
        assert!(HardwareDeviceId::new("").is_none());
        assert!(HardwareDeviceId::new("   ").is_none());
    }
