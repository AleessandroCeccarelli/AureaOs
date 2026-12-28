// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — aurea-drm
// Copyright (C) 2026 Alessandro Ceccarelli

use super::*;

fn base_block(serial: u32) -> [u8; 128] {
    let mut bytes = [0_u8; 128];
    bytes[..8].copy_from_slice(&HEADER);
    // ACM: A=1, C=3, M=13.
    let manufacturer = (1_u16 << 10) | (3_u16 << 5) | 13_u16;
    bytes[8..10].copy_from_slice(&manufacturer.to_be_bytes());
    bytes[10..12].copy_from_slice(&0x1234_u16.to_le_bytes());
    bytes[12..16].copy_from_slice(&serial.to_le_bytes());
    let checksum = bytes[..127]
        .iter()
        .fold(0_u8, |sum, byte| sum.wrapping_add(*byte));
    bytes[127] = 0_u8.wrapping_sub(checksum);
    bytes
}

#[test]
fn extracts_valid_identity_and_numeric_serial() {
    let bytes = base_block(42);
    let identity = parse_edid_identity(&bytes).unwrap();
    assert_eq!(identity.manufacturer(), *b"ACM");
    assert_eq!(identity.product_code(), 0x1234);
    assert_eq!(identity.serial(), Some("42"));
}

#[test]
fn zero_serial_remains_model_only() {
    let bytes = base_block(0);
    let identity = parse_edid_identity(&bytes).unwrap();
    assert_eq!(identity.serial(), None);
}

#[test]
fn rejects_bad_checksum_and_header() {
    let mut bytes = base_block(42);
    bytes[20] ^= 1;
    assert_eq!(
        parse_edid_identity(&bytes),
        Err(EdidIdentityError::InvalidChecksum)
    );
    bytes = base_block(42);
    bytes[0] = 1;
    assert_eq!(
        parse_edid_identity(&bytes),
        Err(EdidIdentityError::InvalidHeader)
    );
}
