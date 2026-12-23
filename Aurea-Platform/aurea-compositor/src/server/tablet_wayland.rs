// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Staged AureaOS tablet-v2 dispatch logic.
//!
//! The dispatch implementation is parameterized over the eventual compositor
//! state so it can be wired in during the protocol cutover. It is intentionally
//! not delegated to AureaCompositor yet: Smithay currently owns the live
//! tablet-v2 Dispatch implementations, and registering both would conflict.

use wayland_protocols::wp::tablet::zv2::server::{
    zwp_tablet_manager_v2::{Request as TabletManagerRequest, ZwpTabletManagerV2},
    zwp_tablet_seat_v2::{Request as TabletSeatRequest, ZwpTabletSeatV2},
};
use wayland_server::{
    backend::ClientId, Client, DataInit, Dispatch, DisplayHandle, GlobalDispatch, New, Resource,
};

/// AureaOS tablet-v2 dispatch implementation, awaiting the atomic cutover.
pub(crate) struct TabletWaylandProtocol;

/// Converts AureaOS tool identity to the stable wire values defined by
/// wp_tablet_tool_v2.type. Keep this mapping independent from libinput enums.
pub(crate) const fn tool_type_wire_value(
    tool_type: aurea_desktop_api::input::InputTabletToolType,
) -> Option<u32> {
    use aurea_desktop_api::input::InputTabletToolType as Tool;
    match tool_type {
        Tool::Pen => Some(0),
        Tool::Eraser => Some(1),
        Tool::Brush => Some(2),
        Tool::Pencil => Some(3),
        Tool::Airbrush => Some(4),
        Tool::Mouse => Some(6),
        Tool::Lens => Some(7),
        Tool::Totem | Tool::Unknown => None,
    }
}

/// Returns only capabilities that the physical device actually reports.
/// The order is deterministic for reproducible Wayland event streams.
pub(crate) fn capability_wire_values(
    metadata: aurea_input::TabletToolMetadata,
) -> Vec<u32> {
    let mut capabilities = Vec::with_capacity(2);
    if metadata.has_tilt {
        capabilities.push(0); // tilt
    }
    if metadata.has_pressure {
        capabilities.push(1); // pressure
    }
    capabilities
}

/// Complete, validated description needed to publish one tablet tool to a
/// Wayland client. Unsupported tool identities are deliberately not published.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct TabletToolWireDescriptor {
    pub tool_type: u32,
    pub hardware_serial: u64,
    pub hardware_id_wacom: u64,
    pub capabilities: Vec<u32>,
}

/// Builds a protocol descriptor without inventing tool types or capabilities.
pub(crate) fn tool_wire_descriptor(
    metadata: aurea_input::TabletToolMetadata,
) -> Option<TabletToolWireDescriptor> {
    Some(TabletToolWireDescriptor {
        tool_type: tool_type_wire_value(metadata.tool_type)?,
        hardware_serial: metadata.hardware_serial,
        hardware_id_wacom: metadata.hardware_id_wacom,
        capabilities: capability_wire_values(metadata),
    })
}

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
        assert_eq!(descriptor.tool_type, 0);
        assert_eq!(descriptor.hardware_serial, 0x1234);
        assert_eq!(descriptor.hardware_id_wacom, 0x5678);
        assert_eq!(descriptor.capabilities, vec![1]);
    }

    #[test]
    fn wire_descriptor_orders_tilt_before_pressure() {
        let descriptor = tool_wire_descriptor(metadata(Tool::Eraser, true, true)).unwrap();
        assert_eq!(descriptor.tool_type, 1);
        assert_eq!(descriptor.capabilities, vec![0, 1]);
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
