// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Protocol-independent descriptors for tablet-v2 pad groups.

/// A pad group description ready to be published through tablet-v2.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct TabletPadGroupWireDescriptor {
    pub index: u32,
    pub current_mode: u32,
    pub mode_count: u32,
    pub buttons: Vec<u32>,
    pub rings: Vec<u32>,
    pub strips: Vec<u32>,
    pub mode_switch_buttons: Vec<u32>,
}

/// Physical pad description, preserving only controls reported by libinput.
///
/// Tablet-v2 requires at least one group. Dials are intentionally absent
/// until the input backend exposes their physical topology.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct TabletPadWireDescriptor {
    pub button_count: u32,
    pub groups: Vec<TabletPadGroupWireDescriptor>,
}

/// Converts a live libinput topology into a validated tablet-v2 description.
/// Invalid or incomplete topology is rejected rather than padded with
/// synthetic groups, controls, or modes.
pub(crate) fn pad_wire_descriptor(
    topology: &aurea_input_linux::TabletPadDescriptor,
) -> Option<TabletPadWireDescriptor> {
    if topology.groups.is_empty() {
        return None;
    }

    let mut groups = Vec::with_capacity(topology.groups.len());
    let mut assigned_buttons = std::collections::HashSet::new();
    let mut assigned_rings = std::collections::HashSet::new();
    let mut assigned_strips = std::collections::HashSet::new();
    for group in &topology.groups {
        if group.mode_count == 0 || group.current_mode >= group.mode_count {
            return None;
        }
        if group
            .buttons
            .iter()
            .any(|button| *button >= topology.button_count)
            || group.rings.iter().any(|ring| *ring >= topology.ring_count)
            || group
                .strips
                .iter()
                .any(|strip| *strip >= topology.strip_count)
            || group
                .mode_switch_buttons
                .iter()
                .any(|button| !group.buttons.contains(button))
        {
            return None;
        }

        if group
            .buttons
            .iter()
            .any(|value| !assigned_buttons.insert(*value))
            || group
                .rings
                .iter()
                .any(|value| !assigned_rings.insert(*value))
            || group
                .strips
                .iter()
                .any(|value| !assigned_strips.insert(*value))
        {
            return None;
        }

        let mut buttons = group.buttons.clone();
        let mut rings = group.rings.clone();
        let mut strips = group.strips.clone();
        let mut mode_switch_buttons = group.mode_switch_buttons.clone();
        buttons.sort_unstable();
        rings.sort_unstable();
        strips.sort_unstable();
        mode_switch_buttons.sort_unstable();
        if buttons.windows(2).any(|pair| pair[0] == pair[1])
            || rings.windows(2).any(|pair| pair[0] == pair[1])
            || strips.windows(2).any(|pair| pair[0] == pair[1])
            || mode_switch_buttons
                .windows(2)
                .any(|pair| pair[0] == pair[1])
        {
            return None;
        }

        groups.push(TabletPadGroupWireDescriptor {
            index: group.index,
            current_mode: group.current_mode,
            mode_count: group.mode_count,
            buttons,
            rings,
            strips,
            mode_switch_buttons,
        });
    }

    groups.sort_by_key(|group| group.index);
    if groups.windows(2).any(|pair| pair[0].index == pair[1].index) {
        return None;
    }

    Some(TabletPadWireDescriptor {
        button_count: topology.button_count,
        groups,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use aurea_input_linux::{TabletPadDescriptor, TabletPadModeGroupDescriptor};

    fn topology() -> TabletPadDescriptor {
        TabletPadDescriptor {
            button_count: 4,
            ring_count: 1,
            strip_count: 1,
            groups: vec![
                TabletPadModeGroupDescriptor {
                    index: 1,
                    current_mode: 0,
                    mode_count: 2,
                    buttons: vec![3, 2],
                    rings: vec![],
                    strips: vec![0],
                    mode_switch_buttons: vec![3],
                },
                TabletPadModeGroupDescriptor {
                    index: 0,
                    current_mode: 1,
                    mode_count: 2,
                    buttons: vec![0, 1],
                    rings: vec![0],
                    strips: vec![],
                    mode_switch_buttons: vec![],
                },
            ],
        }
    }

    #[test]
    fn descriptor_preserves_real_groups_and_orders_them_by_index() {
        let wire = pad_wire_descriptor(&topology()).unwrap();
        assert_eq!(wire.button_count, 4);
        assert_eq!(
            wire.groups
                .iter()
                .map(|group| group.index)
                .collect::<Vec<_>>(),
            vec![0, 1]
        );
        assert_eq!(wire.groups[1].buttons, vec![2, 3]);
        assert_eq!(wire.groups[1].strips, vec![0]);
        assert_eq!(wire.groups[1].mode_switch_buttons, vec![3]);
    }

    #[test]
    fn descriptor_rejects_missing_groups_and_invalid_mode() {
        let mut empty = topology();
        empty.groups.clear();
        assert!(pad_wire_descriptor(&empty).is_none());

        let mut invalid = topology();
        invalid.groups[0].current_mode = invalid.groups[0].mode_count;
        assert!(pad_wire_descriptor(&invalid).is_none());
    }

    #[test]
    fn descriptor_rejects_controls_outside_physical_topology() {
        let mut invalid = topology();
        invalid.groups[0].rings.push(1);
        assert!(pad_wire_descriptor(&invalid).is_none());
    }

    #[test]
    fn descriptor_rejects_controls_assigned_to_multiple_groups() {
        let mut invalid = topology();
        invalid.groups[0].buttons.push(0);
        assert!(pad_wire_descriptor(&invalid).is_none());
    }

    #[test]
    fn descriptor_rejects_duplicate_control_indices() {
        let mut invalid = topology();
        invalid.groups[0].buttons.push(3);
        assert!(pad_wire_descriptor(&invalid).is_none());
    }
}
