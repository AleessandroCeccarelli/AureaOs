// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

use aurea_wayland::{
    WaylandOutputDescription, WaylandOutputId, WaylandOutputMode, WaylandOutputTransform,
};
use wayland_client::protocol::wl_output::WlOutput;
use wayland_protocols::xdg::xdg_output::zv1::client::zxdg_output_manager_v1::ZxdgOutputManagerV1;

use crate::{client::Seen, harness::Harness};

fn panel(id: u64, name: &str, scale_120: u32) -> WaylandOutputDescription {
    WaylandOutputDescription {
        id: WaylandOutputId(id),
        name: name.to_owned(),
        description: format!("Panel {name}"),
        make: "Lenovo".to_owned(),
        model: "330-15AST".to_owned(),
        physical_width_mm: 344,
        physical_height_mm: 193,
        position: (10, 20),
        mode: WaylandOutputMode {
            width_px: 1920,
            height_px: 1080,
            refresh_millihz: 60_000,
        },
        scale_120,
        transform: WaylandOutputTransform::Normal,
    }
}

fn publish(harness: &mut Harness, outputs: Vec<WaylandOutputDescription>) {
    let handle = harness.display.handle();
    harness.state.publish_outputs(&handle, outputs).unwrap();
    harness.pump();
}

#[test]
fn a_published_output_is_a_global_clients_can_bind() {
    let mut harness = Harness::new();
    publish(&mut harness, vec![panel(1, "eDP-1", 120)]);
    assert!(
        harness
            .client
            .registry_globals
            .iter()
            .any(|(_, interface, version)| interface == "wl_output" && *version == 4)
    );
    assert!(
        harness
            .client
            .registry_globals
            .iter()
            .any(|(_, interface, _)| interface == "zxdg_output_manager_v1")
    );
}

#[test]
fn binding_an_output_sends_its_full_description() {
    let mut harness = Harness::new();
    publish(&mut harness, vec![panel(1, "eDP-1", 180)]);
    let _output: WlOutput = harness.bind(4);
    let seen = &harness.client.seen;
    assert!(seen.contains(&Seen::OutputGeometry {
        x: 10,
        y: 20,
        width_mm: 344,
        height_mm: 193,
        make: "Lenovo".into(),
        model: "330-15AST".into(),
    }));
    assert!(seen.contains(&Seen::OutputMode {
        width: 1920,
        height: 1080,
        refresh: 60_000
    }));
    // 150% is announced as the integer 2.
    assert!(seen.contains(&Seen::OutputScale(2)));
    assert!(seen.contains(&Seen::OutputName("eDP-1".into())));
    assert!(seen.contains(&Seen::OutputDescription("Panel eDP-1".into())));
    assert!(seen.contains(&Seen::OutputDone));
}

#[test]
fn xdg_output_reports_the_logical_rectangle() {
    let mut harness = Harness::new();
    publish(&mut harness, vec![panel(1, "eDP-1", 180)]);
    let output: WlOutput = harness.bind(4);
    let manager: ZxdgOutputManagerV1 = harness.bind(3);
    let _xdg = manager.get_xdg_output(&output, &harness.qh, ());
    harness.pump();
    // 1920x1080 at 150% is 1280x720, at the published position.
    assert!(
        harness
            .client
            .seen
            .contains(&Seen::XdgLogicalPosition(10, 20))
    );
    assert!(
        harness
            .client
            .seen
            .contains(&Seen::XdgLogicalSize(1280, 720))
    );
    assert!(harness.client.seen.contains(&Seen::XdgName("eDP-1".into())));
}

#[test]
fn a_changed_output_reaches_clients_that_already_bound_it() {
    let mut harness = Harness::new();
    publish(&mut harness, vec![panel(1, "eDP-1", 120)]);
    let _output: WlOutput = harness.bind(4);
    harness.client.seen.clear();
    publish(&mut harness, vec![panel(1, "eDP-1", 240)]);
    assert!(harness.client.seen.contains(&Seen::OutputScale(2)));
    assert!(harness.client.seen.contains(&Seen::OutputDone));
}

#[test]
fn a_removed_output_disappears_from_the_registry() {
    let mut harness = Harness::new();
    publish(
        &mut harness,
        vec![panel(1, "eDP-1", 120), panel(2, "HDMI-A-1", 120)],
    );
    let outputs = |harness: &Harness| {
        harness
            .client
            .registry_globals
            .iter()
            .filter(|(_, interface, _)| interface == "wl_output")
            .count()
    };
    assert_eq!(outputs(&harness), 2);
    publish(&mut harness, vec![panel(1, "eDP-1", 120)]);
    assert_eq!(outputs(&harness), 1);
}
