// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Tests for the AureaOS tablet lifecycle manager.

use super::*;
use aurea_desktop_api::input::{
    InputButtonState, InputDeviceCapabilities, InputDeviceDescriptor, InputDeviceId, InputDeviceKind, InputTabletToolType,
};
use aurea_input::{TabletToolId, TabletToolMetadata};

    fn metadata() -> TabletToolMetadata {
        TabletToolMetadata {
            tool_type: InputTabletToolType::Pen,
            hardware_serial: 100,
            hardware_id_wacom: 200,
            has_pressure: true,
            has_tilt: true,
        }
    }

    fn descriptor(device: InputDeviceId, kind: InputDeviceKind) -> InputDeviceDescriptor {
        InputDeviceDescriptor {
            id: device,
            kind,
            name: format!("Test tablet {}", device.0),
            vendor_id: None,
            product_id: None,
            persistent_id: None,
            tablet_model: None,
            capabilities: InputDeviceCapabilities::default(),
        }
    }

    fn register_tablet(protocol: &mut NativeTabletProtocol, device: InputDeviceId) {
        protocol.add_device(descriptor(device, InputDeviceKind::Tablet));
    }

    fn tool(device: u64) -> TabletToolId {
        TabletToolId { device: InputDeviceId(device), serial: 100, tool_id: 1 }
    }

    #[test]
    fn pen_tools_cannot_be_registered_against_a_tablet_pad_descriptor() {
        let mut protocol = NativeTabletProtocol::default();
        let id = tool(90);
        protocol.add_device(descriptor(id.device, InputDeviceKind::TabletPad));
        assert!(!protocol.register_tool(id, metadata()));
        assert!(protocol.has_device(id.device));
    }

    #[test]
    fn native_protocol_requires_device_registration_and_tracks_proximity() {
        let mut protocol = NativeTabletProtocol::default();
        let id = tool(1);
        assert!(!protocol.register_tool(id, metadata()));
        register_tablet(&mut protocol, id.device);
        assert!(protocol.register_tool(id, metadata()));
        assert!(protocol.proximity_in(id, 10));
        assert!(!protocol.proximity_in(id, 10));
        assert!(protocol.proximity_out(id, 20));
        assert!(!protocol.proximity_out(id, 20));
        let events = protocol.drain_events().collect::<Vec<_>>();
        assert!(matches!(events[0], NativeTabletEvent::ToolRegistered { .. }));
        assert!(matches!(events[1], NativeTabletEvent::ProximityIn { timestamp: 10, .. }));
        assert!(matches!(events[2], NativeTabletEvent::ProximityOut { timestamp: 20, .. }));
    }

    #[test]
    fn lifecycle_sync_leaves_pen_input_events_queued_in_order() {
        let mut protocol = NativeTabletProtocol::default();
        let id = tool(22);
        register_tablet(&mut protocol, id.device);
        protocol.register_tool(id, metadata());
        protocol.proximity_in(id, 42);

        let lifecycle = protocol.drain_lifecycle_events().collect::<Vec<_>>();
        assert_eq!(lifecycle.len(), 1);
        assert!(matches!(lifecycle[0], NativeTabletEvent::ToolRegistered { .. }));

        let pending_input = protocol.drain_events().collect::<Vec<_>>();
        assert_eq!(pending_input.len(), 1);
        assert!(matches!(
            pending_input[0],
            NativeTabletEvent::ProximityIn { timestamp: 42, .. }
        ));
    }

    #[test]
    fn native_protocol_releases_tip_and_buttons_before_proximity_exit() {
        let mut protocol = NativeTabletProtocol::default();
        let id = tool(2);
        register_tablet(&mut protocol, id.device);
        protocol.register_tool(id, metadata());
        protocol.proximity_in(id, 10);
        assert!(protocol.set_tip(id, 11, true));
        assert!(protocol.set_button(id, 12, 3, InputButtonState::Pressed));
        assert!(protocol.proximity_out(id, 20));
        let events = protocol.drain_events().collect::<Vec<_>>();
        let tail = &events[events.len() - 3..];
        assert!(matches!(tail[0], NativeTabletEvent::Tip { timestamp: 20, pressed: false, .. }));
        assert!(matches!(tail[1], NativeTabletEvent::Button { timestamp: 20, state: InputButtonState::Released, .. }));
        assert!(matches!(tail[2], NativeTabletEvent::ProximityOut { timestamp: 20, .. }));
    }

    #[test]
    fn native_protocol_removal_cleans_only_the_disconnected_device() {
        let mut protocol = NativeTabletProtocol::default();
        let first = tool(3);
        let second = tool(4);
        register_tablet(&mut protocol, first.device);
        register_tablet(&mut protocol, second.device);
        protocol.register_tool(first, metadata());
        protocol.register_tool(second, metadata());
        assert_eq!(protocol.remove_device(first.device), 1);
        assert_eq!(protocol.tool_type(first), None);
        assert_eq!(protocol.tool_type(second), Some(InputTabletToolType::Pen));
    }

    #[test]
    fn metadata_replacement_retires_old_tool_after_releasing_active_state() {
        let mut protocol = NativeTabletProtocol::default();
        let id = tool(5);
        register_tablet(&mut protocol, id.device);
        assert!(protocol.register_tool(id, metadata()));
        assert!(protocol.proximity_in(id, 10));
        assert!(protocol.set_tip(id, 11, true));
        assert!(protocol.set_button(id, 12, 2, InputButtonState::Pressed));

        let replacement = TabletToolMetadata {
            tool_type: InputTabletToolType::Eraser,
            hardware_serial: 101,
            hardware_id_wacom: 201,
            has_pressure: true,
            has_tilt: false,
        };
        assert!(protocol.register_tool(id, replacement));

        let events = protocol.drain_events().collect::<Vec<_>>();
        // Retirement emits the held-state releases and proximity exit before
        // removing the old identity; the replacement is registered afterward.
        let tail = &events[events.len() - 5..];
        assert!(matches!(tail[0], NativeTabletEvent::Tip { pressed: false, .. }));
        assert!(matches!(tail[1], NativeTabletEvent::Button { state: InputButtonState::Released, .. }));
        assert!(matches!(tail[2], NativeTabletEvent::ProximityOut { .. }));
        assert!(matches!(tail[3], NativeTabletEvent::ToolRemoved { .. }));
        assert!(matches!(tail[4], NativeTabletEvent::ToolRegistered { metadata, .. } if metadata == replacement));
        assert_eq!(protocol.tool_type(id), Some(InputTabletToolType::Eraser));
        assert!(protocol.proximity_in(id, 10));
    }

    #[test]
    fn native_protocol_releases_multiple_buttons_in_stable_order() {
        let mut protocol = NativeTabletProtocol::default();
        let id = tool(6);
        register_tablet(&mut protocol, id.device);
        protocol.register_tool(id, metadata());
        protocol.proximity_in(id, 10);
        for button in [9, 2, 7] {
            assert!(protocol.set_button(id, 12, button, InputButtonState::Pressed));
        }

        assert!(protocol.proximity_out(id, 20));
        let events = protocol.drain_events().collect::<Vec<_>>();
        let released = events.iter().filter_map(|event| match event {
            NativeTabletEvent::Button {
                button,
                state: InputButtonState::Released,
                ..
            } => Some(*button),
            _ => None,
        }).collect::<Vec<_>>();
        assert_eq!(released, vec![2, 7, 9]);
    }

    #[test]
    fn native_protocol_removes_multiple_tools_in_stable_identity_order() {
        let mut protocol = NativeTabletProtocol::default();
        let first = TabletToolId { device: InputDeviceId(7), serial: 20, tool_id: 3 };
        let second = TabletToolId { device: InputDeviceId(7), serial: 10, tool_id: 8 };
        let third = TabletToolId { device: InputDeviceId(7), serial: 10, tool_id: 2 };
        register_tablet(&mut protocol, first.device);
        for id in [first, second, third] {
            assert!(protocol.register_tool(id, metadata()));
        }

        assert_eq!(protocol.remove_device(first.device), 3);
        let removed = protocol.drain_events().filter_map(|event| match event {
            NativeTabletEvent::ToolRemoved { id } => Some((id.serial, id.tool_id)),
            _ => None,
        }).collect::<Vec<_>>();
        assert_eq!(removed, vec![(10, 2), (10, 8), (20, 3)]);
    }
