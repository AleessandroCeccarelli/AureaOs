// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Tablet-v2 Wayland protocol modules.
//!
//! The manager and resource dispatch are staged for the eventual atomic
//! cutover from the current Smithay-owned tablet global.

use wayland_protocols::wp::tablet::zv2::server::{
    zwp_tablet_manager_v2::{Request as TabletManagerRequest, ZwpTabletManagerV2},
    zwp_tablet_seat_v2::{Request as TabletSeatRequest, ZwpTabletSeatV2},
};
use wayland_server::{
    Client, ClientId, DataInit, Dispatch, DisplayHandle, GlobalDispatch, New,
};

/// Dispatch implementation for AureaOS-owned tablet-v2 resources.
///
/// This marker keeps protocol dispatch separate from the compositor state;
/// the real global is registered only during the atomic Smithay cutover.
pub(crate) struct TabletWaylandProtocol;

#[path = "tablet_wayland/tool_descriptor.rs"]
mod tool_descriptor;
#[path = "tablet_wayland/client_registry.rs"]
mod client_registry;
#[path = "tablet_wayland/manager.rs"]
mod manager;
#[path = "tablet_wayland/resource_registry.rs"]
mod resource_registry;

pub(crate) use client_registry::TabletClientRegistry;
pub(crate) use manager::TabletWaylandManager;
pub(crate) use resource_registry::{TabletResourceRegistry, TabletSeatId};
pub(crate) use tool_descriptor::{tool_wire_descriptor, TabletToolWireDescriptor};


impl<D> GlobalDispatch<ZwpTabletManagerV2, (), D> for TabletWaylandProtocol
where
    D: Dispatch<ZwpTabletManagerV2, ()> + Dispatch<ZwpTabletSeatV2, ClientId> + 'static,
{
    fn bind(
        _state: &mut D,
        _handle: &DisplayHandle,
        _client: &Client,
        resource: New<ZwpTabletManagerV2>,
        _global_data: &(),
        data_init: &mut DataInit<'_, D>,
    ) {
        data_init.init(resource, ());
    }
}

impl<D> Dispatch<ZwpTabletManagerV2, (), D> for TabletWaylandProtocol
where
    D: Dispatch<ZwpTabletManagerV2, ()> + Dispatch<ZwpTabletSeatV2, ClientId> + 'static,
{
    fn request(
        _state: &mut D,
        client: &Client,
        resource: &ZwpTabletManagerV2,
        request: TabletManagerRequest,
        _data: &(),
        _display: &DisplayHandle,
        data_init: &mut DataInit<'_, D>,
    ) {
        match request {
            TabletManagerRequest::GetTabletSeat { tablet_seat, seat } => {
                let belongs_to_client = seat
                    .client()
                    .is_some_and(|owner| owner.id() == client.id());

                if !belongs_to_client {
                    resource.post_error(0, "wl_seat belongs to a different client");
                    return;
                }

                // ClientId scopes every child resource created for this seat.
                data_init.init(tablet_seat, client.id());
            }
            TabletManagerRequest::Destroy => {}
            _ => {}
        }
    }
}

impl<D> Dispatch<ZwpTabletSeatV2, ClientId, D> for TabletWaylandProtocol {
    fn request(
        _state: &mut D,
        _client: &Client,
        _resource: &ZwpTabletSeatV2,
        request: TabletSeatRequest,
        _data: &ClientId,
        _display: &DisplayHandle,
        _data_init: &mut DataInit<'_, D>,
    ) {
        match request {
            TabletSeatRequest::Destroy => {}
            _ => {}
        }
    }
}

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
