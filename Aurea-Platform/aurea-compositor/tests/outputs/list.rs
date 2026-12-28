// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Native compositor
// Copyright (C) 2026 Alessandro Ceccarelli

use aurea_compositor::service::wayland_outputs::output_descriptions;
use aurea_desktop_api::display::{DisplayId, DisplayLayout};

use crate::support::{display, placement};

fn layout(placements: Vec<aurea_desktop_api::display::DisplayPlacement>) -> DisplayLayout {
    DisplayLayout {
        placements,
        primary_display: Some(DisplayId(1)),
    }
}

#[test]
fn every_placed_display_is_listed() {
    let displays = [display(1, "eDP-1"), display(2, "HDMI-A-1")];
    let outputs = output_descriptions(
        &displays,
        &layout(vec![placement(1, 0, 0), placement(2, 1920, 0)]),
    );
    assert_eq!(outputs.len(), 2);
    assert_eq!(outputs[1].position, (1920, 0));
}

#[test]
fn displays_without_a_placement_are_left_out() {
    let displays = [display(1, "eDP-1"), display(2, "HDMI-A-1")];
    let outputs = output_descriptions(&displays, &layout(vec![placement(1, 0, 0)]));
    assert_eq!(outputs.len(), 1);
    assert_eq!(outputs[0].name, "eDP-1");
}

#[test]
fn disabled_and_disconnected_displays_are_left_out() {
    let mut off = placement(2, 1920, 0);
    off.enabled = false;
    let mut gone = display(3, "DP-1");
    gone.connected = false;
    let displays = [display(1, "eDP-1"), display(2, "HDMI-A-1"), gone];
    let outputs = output_descriptions(
        &displays,
        &layout(vec![placement(1, 0, 0), off, placement(3, 3840, 0)]),
    );
    assert_eq!(outputs.len(), 1);
}

#[test]
fn an_empty_layout_publishes_nothing() {
    assert!(output_descriptions(&[], &layout(vec![])).is_empty());
}
