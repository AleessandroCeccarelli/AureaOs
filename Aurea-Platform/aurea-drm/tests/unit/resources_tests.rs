// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — aurea-drm
// Copyright (C) 2026 Alessandro Ceccarelli

use super::*;

#[test]
fn resource_identifiers_remain_type_distinct_and_round_trip() {
    let connector = DrmConnectorId::new(17);
    let crtc = DrmCrtcId::new(17);
    assert_eq!(connector.raw(), 17);
    assert_eq!(crtc.raw(), 17);
    assert_ne!(format!("{connector:?}"), format!("{crtc:?}"));
}

#[test]
fn invalid_display_dimensions_or_refresh_are_rejected() {
    assert!(DrmDisplayMode::new(0, 1080, 60_000, 148_500, 2200, 1125, 0).is_none());
    assert!(DrmDisplayMode::new(1920, 1080, 0, 148_500, 2200, 1125, 0).is_none());
    assert!(DrmDisplayMode::new(1920, 1080, 60_000, 148_500, 2200, 1125, 0).is_some());
}

#[test]
fn native_timing_is_retained_and_distinguishes_equal_logical_modes() {
    let native = DrmNativeModeTiming::new(
        148_500,
        1920,
        2008,
        2052,
        2200,
        0,
        1080,
        1084,
        1089,
        1125,
        0,
        60,
        0,
        1 << 3,
    );
    let mode = DrmDisplayMode::with_native_timing(60_000, native).unwrap();
    assert_eq!(mode.width(), 1920);
    assert_eq!(mode.height(), 1080);
    assert_eq!(mode.native_timing(), Some(native));
    assert_eq!(mode.native_timing().unwrap().horizontal_sync_start(), 2008);
    assert_eq!(mode.native_timing().unwrap().vertical_sync_end(), 1089);

    let other_native = DrmNativeModeTiming::new(
        148_500,
        1920,
        2010,
        2052,
        2200,
        0,
        1080,
        1084,
        1089,
        1125,
        0,
        60,
        0,
        1 << 3,
    );
    let other_mode = DrmDisplayMode::with_native_timing(60_000, other_native).unwrap();
    assert_ne!(mode, other_mode);
}

#[test]
fn resource_snapshot_is_an_owned_observation() {
    let mode = DrmDisplayMode::new(1920, 1080, 60_000, 148_500, 2200, 1125, 0).unwrap();
    let connector = DrmConnectorResources::new(
        DrmConnectorId::new(3),
        DrmConnectorInterface::DisplayPort,
        2,
        DrmConnectorStatus::Connected,
        vec![8],
        vec![mode],
        Some(mode),
    );
    let snapshot = DrmResourceSnapshot::new(
        vec![connector],
        vec![DrmCrtcId::new(8)],
        vec![DrmPlaneId::new(12)],
    );
    assert_eq!(snapshot.connectors()[0].current_mode(), Some(mode));
    assert_eq!(
        snapshot.connectors()[0].interface(),
        DrmConnectorInterface::DisplayPort
    );
    assert_eq!(snapshot.connectors()[0].interface_id(), 2);
    assert_eq!(snapshot.crtcs()[0].raw(), 8);
    assert_eq!(snapshot.planes()[0].raw(), 12);
}
