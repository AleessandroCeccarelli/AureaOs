// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Maps AureaOS tablet metadata to wp_tablet_tool_v2 wire values.

/// Converts AureaOS tool identity to the stable wire values defined by
/// wp_tablet_tool_v2.type. Keep this mapping independent from libinput enums.
pub(crate) const fn tool_type_wire_value(
    tool_type: aurea_desktop_api::input::InputTabletToolType,
) -> Option<u32> {
    use aurea_desktop_api::input::InputTabletToolType as Tool;
    match tool_type {
        Tool::Pen => Some(0x140),
        Tool::Eraser => Some(0x141),
        Tool::Brush => Some(0x142),
        Tool::Pencil => Some(0x143),
        Tool::Airbrush => Some(0x144),
        Tool::Mouse => Some(0x146),
        Tool::Lens => Some(0x147),
        Tool::Totem | Tool::Unknown => None,
    }
}

/// Returns only capabilities that the physical device actually reports.
/// The order is deterministic for reproducible Wayland event streams.
pub(crate) fn capability_wire_values(metadata: aurea_input::TabletToolMetadata) -> Vec<u32> {
    let mut capabilities = Vec::with_capacity(2);
    if metadata.has_tilt {
        capabilities.push(1); // tilt
    }
    if metadata.has_pressure {
        capabilities.push(2); // pressure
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

impl TabletToolWireDescriptor {
    /// Splits a 64-bit protocol value into its most- and least-significant
    /// 32-bit event arguments, as required by tablet-v2.
    pub(crate) const fn hardware_serial_parts(&self) -> (u32, u32) {
        split_u64(self.hardware_serial)
    }

    pub(crate) const fn hardware_id_wacom_parts(&self) -> (u32, u32) {
        split_u64(self.hardware_id_wacom)
    }
}

const fn split_u64(value: u64) -> (u32, u32) {
    ((value >> 32) as u32, value as u32)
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
    fn wire_descriptor_splits_hardware_ids_into_protocol_halves() {
        let descriptor = TabletToolWireDescriptor {
            tool_type: 0x140,
            hardware_serial: 0x1122_3344_5566_7788,
            hardware_id_wacom: 0x99aa_bbcc_ddee_ff00,
            capabilities: Vec::new(),
        };
        assert_eq!(
            descriptor.hardware_serial_parts(),
            (0x1122_3344, 0x5566_7788)
        );
        assert_eq!(
            descriptor.hardware_id_wacom_parts(),
            (0x99aa_bbcc, 0xddee_ff00)
        );
    }

    #[test]
    fn wire_descriptor_does_not_claim_missing_capabilities() {
        let descriptor = tool_wire_descriptor(metadata(Tool::Mouse, false, false)).unwrap();
        assert!(descriptor.capabilities.is_empty());
    }
}
