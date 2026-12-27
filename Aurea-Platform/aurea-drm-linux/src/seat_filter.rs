// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

use udev::Device;

pub const DEFAULT_SEAT: &str = "seat0";

/// DRM nodes without an explicit ID_SEAT property belong to the default seat.
pub fn belongs_to_seat(device: &Device, requested_seat: &str) -> bool {
    let assigned_seat = device
        .property_value("ID_SEAT")
        .map(|value| value.to_string_lossy());
    assigned_seat
        .as_deref()
        .unwrap_or(DEFAULT_SEAT)
        == requested_seat
}
