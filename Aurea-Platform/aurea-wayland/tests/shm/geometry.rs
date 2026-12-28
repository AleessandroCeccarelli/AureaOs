// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

use aurea_wayland::shm::geometry::{GeometryError, ShmBufferGeometry};
use aurea_wayland::shm::{MAX_SHM_BUFFER_DIMENSION, format::ShmFormat};

const F: ShmFormat = ShmFormat::Argb8888;

fn geometry(
    offset: i32,
    width: i32,
    height: i32,
    stride: i32,
    pool: u64,
) -> Result<ShmBufferGeometry, GeometryError> {
    ShmBufferGeometry::new(offset, width, height, stride, F, pool)
}

#[test]
fn a_rectangle_inside_the_pool_is_accepted() {
    let g = geometry(64, 10, 4, 48, 64 + 48 * 3 + 40).unwrap();
    assert_eq!(
        (g.offset(), g.width(), g.height(), g.stride()),
        (64, 10, 4, 48)
    );
    // The last row only needs its own pixels, not a full stride.
    assert_eq!(g.byte_len(F), 48 * 3 + 40);
}

#[test]
fn the_last_row_may_end_exactly_at_the_end_of_the_pool() {
    assert!(geometry(0, 10, 1, 40, 40).is_ok());
    assert_eq!(geometry(0, 10, 1, 40, 39), Err(GeometryError::OutsidePool));
}

#[test]
fn bad_numbers_are_refused_with_the_matching_reason() {
    assert_eq!(
        geometry(-1, 1, 1, 4, 100),
        Err(GeometryError::NegativeOffset)
    );
    assert_eq!(
        geometry(0, 0, 1, 4, 100),
        Err(GeometryError::EmptyOrNegativeSize)
    );
    assert_eq!(
        geometry(0, 1, -3, 4, 100),
        Err(GeometryError::EmptyOrNegativeSize)
    );
    assert_eq!(
        geometry(0, 10, 1, 39, 100),
        Err(GeometryError::StrideTooSmall)
    );
    assert_eq!(
        geometry(0, 10, 1, -40, 100),
        Err(GeometryError::StrideTooSmall)
    );
}

#[test]
fn oversized_buffers_never_overflow_the_arithmetic() {
    let too_wide = MAX_SHM_BUFFER_DIMENSION as i32 + 1;
    assert_eq!(
        geometry(0, too_wide, 1, i32::MAX, u64::MAX),
        Err(GeometryError::TooLarge)
    );
    assert_eq!(
        geometry(i32::MAX, 16_384, 16_384, i32::MAX, 1 << 20),
        Err(GeometryError::OutsidePool)
    );
}
