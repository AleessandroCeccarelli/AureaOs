// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Native compositor
// Copyright (C) 2026 Alessandro Ceccarelli

use aurea_compositor::service::wayland_outputs::{output_description, output_id};
use aurea_desktop_api::display::{DisplayId, DisplayScale};
use aurea_wayland::WaylandOutputTransform;

use crate::support::{display, placement};

#[test]
fn a_usable_display_becomes_an_output() {
    let output = output_description(&display(1, "eDP-1"), &placement(1, 10, 20)).unwrap();
    assert_eq!(output.name, "eDP-1");
    assert_eq!(output.position, (10, 20));
    assert_eq!(
        (
            output.mode.width_px,
            output.mode.height_px,
            output.mode.refresh_millihz
        ),
        (1920, 1080, 60_000)
    );
    assert_eq!(
        (output.physical_width_mm, output.physical_height_mm),
        (344, 193)
    );
    assert_eq!(output.scale_120, 120);
    assert_eq!(output.transform, WaylandOutputTransform::Normal);
    assert_eq!(output.validate(), Ok(()));
}

#[test]
fn the_scale_is_carried_over_exactly() {
    let mut p = placement(1, 0, 0);
    p.scale = DisplayScale::from_percent(150).unwrap();
    let output = output_description(&display(1, "eDP-1"), &p).unwrap();
    assert_eq!(output.scale_120, 180);
}

#[test]
fn an_unknown_physical_size_is_zero() {
    let mut d = display(1, "eDP-1");
    d.capabilities.physical_size = None;
    let output = output_description(&d, &placement(1, 0, 0)).unwrap();
    assert_eq!(
        (output.physical_width_mm, output.physical_height_mm),
        (0, 0)
    );
}

#[test]
fn unusable_displays_are_not_published() {
    let mut disconnected = display(1, "eDP-1");
    disconnected.connected = false;
    assert!(output_description(&disconnected, &placement(1, 0, 0)).is_none());

    let mut disabled = placement(1, 0, 0);
    disabled.enabled = false;
    assert!(output_description(&display(1, "eDP-1"), &disabled).is_none());

    let mut no_mode = display(1, "eDP-1");
    no_mode.current_mode = None;
    assert!(output_description(&no_mode, &placement(1, 0, 0)).is_none());

    assert!(output_description(&display(1, "eDP-1"), &placement(2, 0, 0)).is_none());
}

#[test]
fn the_output_id_is_stable_and_distinguishes_displays() {
    assert_eq!(output_id(DisplayId(7)), output_id(DisplayId(7)));
    assert_ne!(output_id(DisplayId(7)), output_id(DisplayId(8)));
    assert_ne!(output_id(DisplayId(1 << 64)), output_id(DisplayId(0)));
}
