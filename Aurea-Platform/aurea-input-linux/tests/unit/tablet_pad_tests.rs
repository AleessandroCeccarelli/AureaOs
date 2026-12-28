// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — aurea-input-linux
// Copyright (C) 2026 Alessandro Ceccarelli

use super::*;

#[test]
fn topology_descriptor_keeps_empty_control_families_empty() {
    let descriptor = TabletPadDescriptor {
        button_count: 4,
        ring_count: 0,
        strip_count: 1,
        groups: vec![TabletPadModeGroupDescriptor {
            index: 0,
            current_mode: 0,
            mode_count: 1,
            buttons: vec![0, 1, 2, 3],
            rings: vec![],
            strips: vec![0],
            mode_switch_buttons: vec![],
        }],
    };

    assert_eq!(descriptor.button_count, 4);
    assert!(descriptor.groups[0].rings.is_empty());
    assert_eq!(descriptor.groups[0].strips, vec![0]);
}

#[test]
fn topology_descriptor_preserves_multiple_group_membership() {
    let groups = vec![
        TabletPadModeGroupDescriptor {
            index: 0,
            current_mode: 1,
            mode_count: 3,
            buttons: vec![0, 1],
            rings: vec![0],
            strips: vec![],
            mode_switch_buttons: vec![1],
        },
        TabletPadModeGroupDescriptor {
            index: 1,
            current_mode: 0,
            mode_count: 2,
            buttons: vec![2],
            rings: vec![],
            strips: vec![0],
            mode_switch_buttons: vec![],
        },
    ];

    assert_eq!(groups[0].mode_switch_buttons, vec![1]);
    assert_eq!(groups[1].buttons, vec![2]);
    assert_eq!(groups[1].strips, vec![0]);
}
