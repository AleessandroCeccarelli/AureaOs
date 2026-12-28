// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — aurea-display
// Copyright (C) 2026 Alessandro Ceccarelli

use super::*;
use crate::DisplayDeviceRuntime;

fn evidence(serial: Option<&str>, connector: &str) -> DisplayIdentityEvidence {
    DisplayIdentityEvidence::new(connector, *b"ACM", 0x1234, serial.map(str::to_owned))
        .expect("valid physical identity evidence")
}

fn active_device(device_number: u64) -> DisplayDeviceRuntime {
    let identity = DrmDeviceIdentity::from_device_number(device_number)
        .expect("nonzero DRM device number");
    let mut device = DisplayDeviceRuntime::new(identity);
    device
        .activate_after_session_open()
        .expect("activate device");
    device
}

#[test]
fn duplicate_serials_are_ambiguous_across_different_gpus() {
    let mut registry = DisplayOutputRegistry::new();
    let mut first_device = active_device(0x101);
    let mut second_device = active_device(0x202);

    first_device
        .register_output(
            &mut registry,
            DrmConnectorId::new(1),
            DrmCrtcId::new(10),
            evidence(Some("UNIT-01"), "/sys/gpu0#DP-1"),
        )
        .expect("register first output");
    second_device
        .register_output(
            &mut registry,
            DrmConnectorId::new(1),
            DrmCrtcId::new(10),
            evidence(Some("UNIT-01"), "/sys/gpu1#DP-1"),
        )
        .expect("register second output");

    assert_eq!(
        registry.resolve_physical_identity(&evidence(Some("UNIT-01"), "/remembered")),
        DisplayIdentityMatch::Ambiguous,
    );
}

#[test]
fn unique_serial_identity_resolves_across_the_domain_registry() {
    let mut registry = DisplayOutputRegistry::new();
    let mut device = active_device(0x303);
    let output = device
        .register_output(
            &mut registry,
            DrmConnectorId::new(4),
            DrmCrtcId::new(12),
            evidence(Some("UNIT-02"), "/sys/gpu0#HDMI-A-1"),
        )
        .expect("register output");

    assert_eq!(
        registry.resolve_physical_identity(&evidence(Some("UNIT-02"), "/remembered")),
        DisplayIdentityMatch::Unique(DisplayId(output.id().raw())),
    );
}

#[test]
fn model_only_identity_never_resolves_automatically() {
    let mut registry = DisplayOutputRegistry::new();
    let mut device = active_device(0x404);
    device
        .register_output(
            &mut registry,
            DrmConnectorId::new(5),
            DrmCrtcId::new(13),
            evidence(None, "/sys/gpu0#DP-2"),
        )
        .expect("register output");

    assert_eq!(
        registry.resolve_physical_identity(&evidence(None, "/remembered")),
        DisplayIdentityMatch::NeedsReview,
    );
}
