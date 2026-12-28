// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Native compositor
// Copyright (C) 2026 Alessandro Ceccarelli

use aurea_wayland::{OutputRegistryError, WaylandCoreState};
use wayland_server::Display;

use crate::support::output;

#[test]
fn publishing_reports_what_changed() {
    let display = Display::<WaylandCoreState>::new().unwrap();
    let handle = display.handle();
    let mut state = WaylandCoreState::default();
    state.initialize(&handle);

    let first = state
        .publish_outputs(&handle, vec![output(1, "eDP-1"), output(2, "HDMI-A-1")])
        .unwrap();
    assert_eq!(first.added.len(), 2);

    let mut scaled = output(1, "eDP-1");
    scaled.scale_120 = 180;
    let second = state
        .publish_outputs(&handle, vec![scaled, output(2, "HDMI-A-1")])
        .unwrap();
    assert_eq!((second.updated.len(), second.added.len()), (1, 0));

    let third = state
        .publish_outputs(&handle, vec![output(1, "eDP-1")])
        .unwrap();
    assert_eq!(third.removed.len(), 1);
}

#[test]
fn a_refused_list_leaves_the_published_outputs_alone() {
    let display = Display::<WaylandCoreState>::new().unwrap();
    let handle = display.handle();
    let mut state = WaylandCoreState::default();
    state.initialize(&handle);
    state
        .publish_outputs(&handle, vec![output(1, "eDP-1")])
        .unwrap();

    assert_eq!(
        state.publish_outputs(&handle, vec![output(2, "A"), output(3, "A")]),
        Err(OutputRegistryError::DuplicateName)
    );
    // The earlier output is still there: publishing it again changes nothing.
    assert!(
        state
            .publish_outputs(&handle, vec![output(1, "eDP-1")])
            .unwrap()
            .is_empty()
    );
}
