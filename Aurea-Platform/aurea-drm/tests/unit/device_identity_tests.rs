// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — aurea-drm
// Copyright (C) 2026 Alessandro Ceccarelli

use super::*;
#[test]
fn rejects_zero_device_number() {
    assert!(DrmDeviceIdentity::from_device_number(0).is_none());
}
#[test]
fn preserves_kernel_device_number() {
    let identity = DrmDeviceIdentity::from_device_number(0x1234).unwrap();
    assert_eq!(identity.device_number(), 0x1234);
    assert_eq!(identity.to_string(), "drm:1234");
}
