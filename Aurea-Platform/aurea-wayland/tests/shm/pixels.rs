// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

use aurea_wayland::shm::pixels::{ShmPixels, ShmReadError};
use aurea_wayland::shm::{format::ShmFormat, storage::StorageError};

#[test]
fn rows_stop_at_the_last_pixel_of_the_row() {
    let pixels = ShmPixels {
        width: 2,
        height: 2,
        stride: 12,
        format: ShmFormat::Argb8888,
        data: (0..20).collect(),
    };
    assert_eq!(pixels.row(0).unwrap().len(), 8);
    assert_eq!(pixels.row(1).unwrap(), &[12, 13, 14, 15, 16, 17, 18, 19]);
    assert!(pixels.row(2).is_none());
}

#[test]
fn storage_failures_map_to_read_failures() {
    assert_eq!(
        ShmReadError::from(StorageError::Truncated),
        ShmReadError::Truncated
    );
    assert_eq!(
        ShmReadError::from(StorageError::TooSmall),
        ShmReadError::Truncated
    );
    assert_eq!(ShmReadError::from(StorageError::Io), ShmReadError::Io);
}
