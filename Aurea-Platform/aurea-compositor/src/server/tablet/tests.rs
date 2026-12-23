// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Tests for the AureaOS tablet lifecycle manager.

use super::*;
use aurea_desktop_api::input::{
    InputButtonState, InputDeviceId, InputTabletPadEvent, InputTabletToolType,
    InputTabletPadAxisSource,
};
use aurea_input::{TabletToolId, TabletToolMetadata};

    use aurea_desktop_api::input::InputTabletToolType;

    fn metadata() -> TabletToolMetadata {
        TabletToolMetadata {
            tool_type: InputTabletToolType::Pen,
            hardware_serial: 100,
            hardware_id_wacom: 200,
            has_pressure: true,
            has_tilt: true,
        }
    }

    fn tool(device: u64) -> TabletToolId {
        TabletToolId { device: InputDeviceId(device), serial: 100, tool_id: 1 }
    }

    #[test]
    fn native_protocol_requires_device_registration_and_tracks_proximity() {
        let mut protocol = NativeTabletProtocol::default();
        let id = tool(1);
        assert!(!protocol.register_tool(id, metadata()));
        protocol.add_device(id.device);
        assert!(protocol.register_tool(id, metadata()));
        assert!(protocol.proximity_in(id));
        assert!(!protocol.proximity_in(id));
        assert!(protocol.proximity_out(id));
        assert!(!protocol.proximity_out(id));
        let events = protocol.drain_events().collect::<Vec<_>>();
        assert!(matches!(events[0], NativeTabletEvent::ToolRegistered { .. }));
        assert!(matches!(events[1], NativeTabletEvent::ProximityIn { .. }));
        assert!(matches!(events[2], NativeTabletEvent::ProximityOut { .. }));
    }

    #[test]
    fn native_protocol_releases_tip_and_buttons_before_proximity_exit() {
        let mut protocol = NativeTabletProtocol::default();
        let id = tool(2);
        protocol.add_device(id.device);
        protocol.register_tool(id, metadata());
        protocol.proximity_in(id);
        assert!(protocol.set_tip(id, true));
        assert!(protocol.set_button(id, 3, InputButtonState::Pressed));
        assert!(protocol.proximity_out(id));
        let events = protocol.drain_events().collect::<Vec<_>>();
        let tail = &events[events.len() - 3..];
        assert!(matches!(tail[0], NativeTabletEvent::Tip { pressed: false, .. }));
        assert!(matches!(tail[1], NativeTabletEvent::Button { state: InputButtonState::Released, .. }));
        assert!(matches!(tail[2], NativeTabletEvent::ProximityOut { .. }));
    }

    #[test]
    fn native_protocol_validates_and_queues_pad_events() {
        let mut protocol = NativeTabletProtocol::default();
        let device = InputDeviceId(9);
        protocol.add_device(device);
        let accepted = protocol.apply_pad_event(device, InputTabletPadEvent::Ring {
            timestamp: aurea_desktop_api::input::InputEventTimestampMicros(10),
            ring: 0,
            position_degrees: 90.0,
            source: aurea_desktop_api::input::InputTabletPadAxisSource::Finger,
            mode: 0,
        });
        assert!(accepted);
        let invalid = protocol.apply_pad_event(device, InputTabletPadEvent::Strip {
            timestamp: aurea_desktop_api::input::InputEventTimestampMicros(11),
            strip: 0,
            position: f64::NAN,
            source: aurea_desktop_api::input::InputTabletPadAxisSource::Finger,
            mode: 0,
        });
        assert!(!invalid);
        assert!(matches!(
            protocol.drain_events().next(),
            Some(NativeTabletEvent::PadRing { position_degrees: 90.0, .. })
        ));
    }

    #[test]
    fn native_protocol_preserves_semantic_pad_keys() {
        let mut protocol = NativeTabletProtocol::default();
        let device = InputDeviceId(19);
        protocol.add_device(device);
        let accepted = protocol.apply_pad_event(device, InputTabletPadEvent::Key {
            timestamp: aurea_desktop_api::input::InputEventTimestampMicros(42),
            key_code: 0x1008,
            state: InputButtonState::Pressed,
        });
        assert!(accepted);
        assert!(matches!(
            protocol.drain_events().next(),
            Some(NativeTabletEvent::PadKey {
                timestamp: 42,
                key_code: 0x1008,
                state: InputButtonState::Pressed,
                ..
            })
        ));
    }

    #[test]
    fn native_protocol_removal_cleans_only_the_disconnected_device() {
        let mut protocol = NativeTabletProtocol::default();
        let first = tool(3);
        let second = tool(4);
        protocol.add_device(first.device);
        protocol.add_device(second.device);
        protocol.register_tool(first, metadata());
        protocol.register_tool(second, metadata());
        assert_eq!(protocol.remove_device(first.device), 1);
        assert_eq!(protocol.tool_type(first), None);
        assert_eq!(protocol.tool_type(second), Some(InputTabletToolType::Pen));
    }
