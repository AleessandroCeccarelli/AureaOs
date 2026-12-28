// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

use aurea_wayland::shm::buffer::ShmBufferObjectData;
use aurea_wayland::shm::{
    ShmReadError, accounting::ShmAccounting, format::ShmFormat, geometry::ShmBufferGeometry,
    pool::ShmPool, storage::ShmStorage,
};
use std::sync::Arc;

use crate::support;

/// A 3x2 Xrgb8888 buffer at offset 8 with a 16-byte stride; every byte is
/// its own offset in the pool, so reads can be checked exactly.
fn buffer() -> (ShmBufferObjectData, std::fs::File) {
    let content: Vec<u8> = (0..64).collect();
    let accounting = Arc::new(ShmAccounting::default());
    let reservation = accounting.reserve_pool(&support::client_id(), 64).unwrap();
    let (fd, handle) = support::pool_fd(&content);
    let pool = ShmPool::new(ShmStorage::new(fd, 64).unwrap(), 64, reservation);
    let format = ShmFormat::Xrgb8888;
    let geometry = ShmBufferGeometry::new(8, 3, 2, 16, format, 64).unwrap();
    let slot = pool.acquire_buffer_slot().unwrap();
    (ShmBufferObjectData::new(slot, geometry, format), handle)
}

#[test]
fn pixels_are_copied_with_the_buffer_stride() {
    let (buffer, _handle) = buffer();
    let info = buffer.info().unwrap();
    assert_eq!((info.width, info.height, info.stride), (3, 2, 16));
    let pixels = buffer.read_pixels().unwrap().unwrap();
    assert_eq!(pixels.row(0).unwrap(), &(8..20).collect::<Vec<u8>>()[..]);
    assert_eq!(pixels.row(1).unwrap(), &(24..36).collect::<Vec<u8>>()[..]);
    assert!(pixels.row(2).is_none());
}

#[test]
fn a_buffer_keeps_its_pool_alive() {
    let (buffer, _handle) = buffer();
    // The pool object is gone from the client's point of view; reading works.
    assert!(buffer.read_pixels().unwrap().is_ok());
}

#[test]
fn a_truncated_pool_is_reported_not_drawn() {
    let (buffer, handle) = buffer();
    handle.set_len(20).unwrap();
    assert_eq!(buffer.read_pixels().unwrap(), Err(ShmReadError::Truncated));
}

#[test]
fn a_refused_buffer_has_nothing_to_read() {
    let refused = ShmBufferObjectData::refused();
    assert!(refused.info().is_none());
    assert!(refused.read_pixels().is_none());
}
