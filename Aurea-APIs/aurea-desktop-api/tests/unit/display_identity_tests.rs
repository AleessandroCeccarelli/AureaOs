// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — aurea-desktop-api
// Copyright (C) 2026 Alessandro Ceccarelli

use super::*;

fn evidence(serial: Option<&str>, connector: &str) -> DisplayIdentityEvidence {
    DisplayIdentityEvidence::new(connector, *b"ACM", 0x1234, serial.map(str::to_owned))
        .expect("valid test identity")
}

#[test]
fn persistent_key_requires_unit_serial_and_ignores_connector_path() {
    let first = evidence(Some("UNIT:01"), "/sys/gpu0#DP-1");
    let moved = evidence(Some("UNIT:01"), "/sys/gpu0#HDMI-A-1");
    let model_only = evidence(None, "/sys/gpu0#DP-1");

    assert_eq!(first.persistent_unit_key(), moved.persistent_unit_key());
    assert!(first.persistent_unit_key().is_some());
    assert_eq!(model_only.persistent_unit_key(), None);
}

#[test]
fn persistent_key_encodes_serial_without_delimiter_collisions() {
    let first = evidence(Some("A:B"), "/sys/gpu0#DP-1");
    let second = evidence(Some("A"), "/sys/gpu0#DP-1");
    assert_ne!(first.persistent_unit_key(), second.persistent_unit_key());
}

#[test]
fn debug_output_redacts_connector_path_and_unit_serial() {
    let evidence = evidence(Some("PRIVATE-SERIAL-8472"), "/sys/devices/private-port");
    let debug = format!("{evidence:?}");

    assert!(!debug.contains("PRIVATE-SERIAL-8472"));
    assert!(!debug.contains("/sys/devices/private-port"));
    assert!(debug.contains("[redacted]"));
    assert!(debug.contains("has_unit_serial"));
}

#[test]
fn resolver_rejects_duplicate_unit_serials() {
    let remembered = evidence(Some("UNIT-01"), "/sys/gpu0#DP-1");
    let current = vec![
        (DisplayId(1), evidence(Some("UNIT-01"), "/sys/gpu0#DP-1")),
        (DisplayId(2), evidence(Some("UNIT-01"), "/sys/gpu1#DP-1")),
    ];
    assert_eq!(
        DisplayIdentityResolver::resolve(&remembered, &current),
        DisplayIdentityMatch::Ambiguous
    );
}
