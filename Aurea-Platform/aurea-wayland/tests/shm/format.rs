// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

use aurea_wayland::shm::format::ShmFormat;
use wayland_server::protocol::wl_shm::Format;

#[test]
fn the_two_mandatory_formats_round_trip() {
    for format in ShmFormat::ALL {
        assert_eq!(ShmFormat::from_protocol(format.to_protocol()), Some(format));
        assert_eq!(format.bytes_per_pixel(), 4);
    }
    assert!(ShmFormat::Argb8888.has_alpha());
    assert!(!ShmFormat::Xrgb8888.has_alpha());
}

#[test]
fn other_formats_are_refused_until_a_converter_exists() {
    assert_eq!(ShmFormat::from_protocol(Format::Rgb565), None);
    assert_eq!(ShmFormat::from_protocol(Format::Abgr8888), None);
}
