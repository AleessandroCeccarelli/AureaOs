// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Tablet-v2 Wayland protocol modules.
//!
//! The manager and resource dispatch are staged for the eventual atomic
//! cutover from the current Smithay-owned tablet global.

#[path = "tablet_wayland/event_translation.rs"]
mod event_translation;
#[path = "tablet_wayland/manager.rs"]
mod manager;
#[path = "tablet_wayland/pad_descriptor.rs"]
mod pad_descriptor;
#[path = "tablet_wayland/pad_event_translation.rs"]
mod pad_event_translation;
#[path = "tablet_wayland/resource_registry.rs"]
mod resource_registry;
/// Protocol-independent tablet-v2 publication model.
///
/// Wayland resource dispatch is intentionally not declared here: it must be
/// implemented on the actual compositor state during the atomic replacement
/// of Smithay's tablet-manager delegation, never on a detached marker type.
#[path = "tablet_wayland/tool_descriptor.rs"]
mod tool_descriptor;

pub(crate) use event_translation::{TabletToolWireEvent, translate_tool_events};
pub(crate) use manager::{
    TabletPadDelivery, TabletPadPublication, TabletPadSnapshot, TabletToolPublication,
    TabletWaylandManager,
};
pub(crate) use pad_descriptor::{
    TabletPadGroupWireDescriptor, TabletPadWireDescriptor, pad_wire_descriptor,
};
pub(crate) use pad_event_translation::{TabletPadWireEvent, translate_pad_events};
pub(crate) use resource_registry::{TabletResourceRegistry, TabletSeatId};
pub(crate) use tool_descriptor::{TabletToolWireDescriptor, tool_wire_descriptor};

#[cfg(test)]
mod tests {
    use super::*;
    use aurea_desktop_api::input::InputTabletToolType as Tool;
    use aurea_input::TabletToolMetadata;

    fn metadata(tool_type: Tool, pressure: bool, tilt: bool) -> TabletToolMetadata {
        TabletToolMetadata {
            tool_type,
            hardware_serial: 0x1234,
            hardware_id_wacom: 0x5678,
            has_pressure: pressure,
            has_tilt: tilt,
        }
    }

    #[test]
    fn wire_descriptor_preserves_identity_and_only_real_capabilities() {
        let descriptor = tool_wire_descriptor(metadata(Tool::Pen, true, false)).unwrap();
        assert_eq!(descriptor.tool_type, 0x140);
        assert_eq!(descriptor.hardware_serial, 0x1234);
        assert_eq!(descriptor.hardware_id_wacom, 0x5678);
        assert_eq!(descriptor.capabilities, vec![2]);
    }

    #[test]
    fn wire_descriptor_orders_tilt_before_pressure() {
        let descriptor = tool_wire_descriptor(metadata(Tool::Eraser, true, true)).unwrap();
        assert_eq!(descriptor.tool_type, 0x141);
        assert_eq!(descriptor.capabilities, vec![1, 2]);
    }

    #[test]
    fn wire_descriptor_omits_unknown_and_unsupported_tools() {
        assert!(tool_wire_descriptor(metadata(Tool::Unknown, true, true)).is_none());
        assert!(tool_wire_descriptor(metadata(Tool::Totem, true, true)).is_none());
    }

    #[test]
    fn wire_descriptor_does_not_claim_missing_capabilities() {
        let descriptor = tool_wire_descriptor(metadata(Tool::Mouse, false, false)).unwrap();
        assert!(descriptor.capabilities.is_empty());
    }
}
