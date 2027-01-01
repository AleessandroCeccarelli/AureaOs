// SPDX-License-Identifier: GPL-3.0-or-later
// AureaOS — Shared Font Services

use crate::{FontServiceError, FontVariationAxis, read_variation_axes};

const FVAR_HEADER_SIZE: usize = 16;
const FVAR_AXIS_RECORD_SIZE: usize = 20;

fn test_font(axis_tag: &[u8; 4], minimum: i32, default: i32, maximum: i32) -> Vec<u8> {
    let mut data = vec![0_u8; 12 + 16 + FVAR_HEADER_SIZE + FVAR_AXIS_RECORD_SIZE];
    data[0..4].copy_from_slice(b"\0\x01\0\0");
    data[4..6].copy_from_slice(&1_u16.to_be_bytes());
    data[12..16].copy_from_slice(b"fvar");
    data[20..24].copy_from_slice(&28_u32.to_be_bytes());
    data[24..28].copy_from_slice(&36_u32.to_be_bytes());
    data[28..30].copy_from_slice(&1_u16.to_be_bytes());
    data[30..32].copy_from_slice(&0_u16.to_be_bytes());
    data[32..34].copy_from_slice(&(FVAR_HEADER_SIZE as u16).to_be_bytes());
    data[36..38].copy_from_slice(&1_u16.to_be_bytes());
    data[38..40].copy_from_slice(&(FVAR_AXIS_RECORD_SIZE as u16).to_be_bytes());
    data[44..48].copy_from_slice(axis_tag);
    data[48..52].copy_from_slice(&minimum.to_be_bytes());
    data[52..56].copy_from_slice(&default.to_be_bytes());
    data[56..60].copy_from_slice(&maximum.to_be_bytes());
    data
}

#[test]
fn reads_valid_fvar_axis_metadata() {
    let data = test_font(b"wght", 100 << 16, 400 << 16, 900 << 16);
    assert_eq!(
        read_variation_axes(&data, 0).unwrap(),
        vec![FontVariationAxis {
            tag: *b"wght",
            minimum: 100 << 16,
            default: 400 << 16,
            maximum: 900 << 16,
        }]
    );
}

#[test]
fn rejects_invalid_axis_ranges_and_face_indices() {
    let data = test_font(b"wght", 900 << 16, 400 << 16, 100 << 16);
    assert_eq!(
        read_variation_axes(&data, 0).unwrap_err(),
        FontServiceError::InvalidFaceMetadata
    );
    let valid = test_font(b"wght", 100 << 16, 400 << 16, 900 << 16);
    assert_eq!(
        read_variation_axes(&valid, 1).unwrap_err(),
        FontServiceError::InvalidFaceMetadata
    );
}

#[test]
fn rejects_truncated_variation_instance_records() {
    let mut data = test_font(b"wght", 100 << 16, 400 << 16, 900 << 16);
    data[40..42].copy_from_slice(&1_u16.to_be_bytes());
    data[42..44].copy_from_slice(&8_u16.to_be_bytes());
    assert_eq!(
        read_variation_axes(&data, 0).unwrap_err(),
        FontServiceError::InvalidFaceMetadata
    );
}

#[test]
fn rejects_duplicate_variation_axis_tags() {
    let mut data = vec![0_u8; 12 + 16 + FVAR_HEADER_SIZE + 2 * FVAR_AXIS_RECORD_SIZE];
    data[0..4].copy_from_slice(b"\0\x01\0\0");
    data[4..6].copy_from_slice(&1_u16.to_be_bytes());
    data[12..16].copy_from_slice(b"fvar");
    data[20..24].copy_from_slice(&28_u32.to_be_bytes());
    data[24..28].copy_from_slice(&56_u32.to_be_bytes());
    data[28..30].copy_from_slice(&1_u16.to_be_bytes());
    data[32..34].copy_from_slice(&(FVAR_HEADER_SIZE as u16).to_be_bytes());
    data[36..38].copy_from_slice(&2_u16.to_be_bytes());
    data[38..40].copy_from_slice(&(FVAR_AXIS_RECORD_SIZE as u16).to_be_bytes());
    for record in [44_usize, 64_usize] {
        data[record..record + 4].copy_from_slice(b"wght");
        data[record + 4..record + 8].copy_from_slice(&(100_i32 << 16).to_be_bytes());
        data[record + 8..record + 12].copy_from_slice(&(400_i32 << 16).to_be_bytes());
        data[record + 12..record + 16].copy_from_slice(&(900_i32 << 16).to_be_bytes());
    }
    assert_eq!(
        read_variation_axes(&data, 0).unwrap_err(),
        FontServiceError::InvalidFaceMetadata
    );
}
