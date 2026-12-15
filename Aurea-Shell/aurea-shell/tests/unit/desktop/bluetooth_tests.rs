// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-Shell/aurea-shell/src/desktop/bluetooth.rs.
use super::*;

    fn device(id: &str) -> BluetoothDeviceState {
        BluetoothDeviceState {
            id: id.to_owned(),
            name: Some(id.to_owned()),
            paired: false,
            connected: false,
            trusted: false,
            battery_percentage: None,
            service_uuids: Vec::new(),
        }
    }

    fn prompt(request_id: u64, device_id: &str) -> BluetoothPairingPromptState {
        BluetoothPairingPromptState {
            request_id,
            device_id: device_id.to_owned(),
            kind: BluetoothPairingPromptKind::AuthorizePairing,
        }
    }

    #[test]
    fn inventory_refresh_removes_prompts_for_disappeared_devices() {
        let mut state = BluetoothInventoryState::default();
        state.replace(
            Vec::new(),
            vec![device("/device/one"), device("/device/two")],
        );
        state.upsert_pairing_prompt(prompt(1, "/device/one"));
        state.upsert_pairing_prompt(prompt(2, "/device/two"));

        state.replace(Vec::new(), vec![device("/device/two")]);

        assert_eq!(state.pending_pairing_prompts().len(), 1);
        assert_eq!(state.pending_pairing_prompts()[0].request_id, 2);
    }

    #[test]
    fn repeated_request_id_updates_existing_prompt_without_growing_queue() {
        let mut state = BluetoothInventoryState::default();
        state.upsert_pairing_prompt(prompt(7, "/device/old"));
        let mut refreshed = prompt(7, "/device/new");
        refreshed.kind = BluetoothPairingPromptKind::ConfirmPasskey { passkey: 123_456 };

        state.upsert_pairing_prompt(refreshed);

        assert_eq!(state.pending_pairing_prompts().len(), 1);
        assert_eq!(state.pending_pairing_prompts()[0].device_id, "/device/new");
        assert_eq!(
            state.pending_pairing_prompts()[0].kind,
            BluetoothPairingPromptKind::ConfirmPasskey { passkey: 123_456 }
        );
    }

    #[test]
    fn pairing_prompt_queue_is_bounded_and_evicts_oldest_entry() {
        let mut state = BluetoothInventoryState::default();
        for request_id in 1..=BluetoothInventoryState::MAX_PENDING_PAIRING_PROMPTS as u64 + 1 {
            state.upsert_pairing_prompt(prompt(request_id, "/device/peer"));
        }

        assert_eq!(
            state.pending_pairing_prompts().len(),
            BluetoothInventoryState::MAX_PENDING_PAIRING_PROMPTS
        );
        assert_eq!(state.pending_pairing_prompts()[0].request_id, 2);
    }

    #[test]
    fn bluez_unavailability_clears_inventory_and_pending_prompts() {
        let mut state = BluetoothInventoryState::default();
        state.replace(Vec::new(), vec![device("/device/peer")]);
        state.upsert_pairing_prompt(prompt(1, "/device/peer"));

        state.mark_unavailable();

        assert!(!state.available());
        assert!(state.adapters().is_empty());
        assert!(state.devices().is_empty());
        assert!(state.pending_pairing_prompts().is_empty());
    }
