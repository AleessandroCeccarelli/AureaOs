// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — aurea-display
// Copyright (C) 2026 Alessandro Ceccarelli

use super::*;

fn identity() -> DisplayModeCatalogIdentity {
    DisplayModeCatalogIdentity::new(
        DrmDeviceIdentity::from_device_number(0x44).unwrap(),
        3,
        DrmConnectorId::new(7),
        9,
    )
    .unwrap()
}

fn mode(sync_start: u16) -> DrmDisplayMode {
    let native = DrmNativeModeTiming::new(
        148_500,
        1920,
        sync_start,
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
    DrmDisplayMode::with_native_timing(60_000, native).unwrap()
}

#[test]
fn resolves_unique_logical_mode_to_exact_native_record() {
    let catalog = DisplayNativeModeCatalog::new(identity(), &[mode(2008)]).unwrap();
    let logical = catalog.supported_modes()[0];
    let bound = catalog.resolve(logical).unwrap();
    assert_eq!(bound.snapshot_index(), 0);
    assert_eq!(bound.native_timing().horizontal_sync_start(), 2008);
    assert_eq!(bound.catalog(), identity());
}

#[test]
fn refuses_duplicate_logical_modes_with_distinct_native_timings() {
    let catalog = DisplayNativeModeCatalog::new(identity(), &[mode(2008), mode(2010)]).unwrap();
    let logical = catalog.supported_modes()[0];
    assert_eq!(
        catalog.resolve(logical),
        Err(DisplayModeCatalogError::AmbiguousLogicalMode { matches: 2 }),
    );
}

#[test]
fn refuses_modes_without_a_native_record() {
    let logical_only = DrmDisplayMode::new(1920, 1080, 60_000, 148_500, 2200, 1125, 0).unwrap();
    assert_eq!(
        DisplayNativeModeCatalog::new(identity(), &[logical_only]).unwrap_err(),
        DisplayModeCatalogError::MissingNativeTiming { snapshot_index: 0 },
    );
}
