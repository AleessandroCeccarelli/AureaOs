// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Shared Font Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Bounded readers for small OpenType metadata tables.
//!
//! This module intentionally parses only the SFNT/TTC directory and the fvar
//! axis records. It does not shape, rasterize, execute font programs or expose
//! backend-specific parser objects.

use crate::{
    error::{FontServiceError, FontServiceResult},
    face::FontVariationAxis,
};

const MAX_TABLES: usize = 4096;
const MAX_AXES: usize = 64;
const SFNT_HEADER_SIZE: usize = 12;
const TABLE_RECORD_SIZE: usize = 16;
const FVAR_HEADER_SIZE: usize = 16;
const FVAR_AXIS_RECORD_MIN_SIZE: usize = 20;

/// Reads validated variation axes from one face in an SFNT or TrueType
/// Collection. A face without an fvar table returns an empty vector.
pub fn read_variation_axes(
    data: &[u8],
    face_index: u32,
) -> FontServiceResult<Vec<FontVariationAxis>> {
    let sfnt_offset = face_offset(data, face_index)?;
    let table_count = read_u16(data, sfnt_offset + 4)? as usize;
    if table_count > MAX_TABLES {
        return Err(FontServiceError::InvalidFaceMetadata);
    }

    let directory_end = sfnt_offset
        .checked_add(SFNT_HEADER_SIZE)
        .and_then(|value| value.checked_add(table_count.checked_mul(TABLE_RECORD_SIZE)?))
        .ok_or(FontServiceError::InvalidFaceMetadata)?;
    if directory_end > data.len() {
        return Err(FontServiceError::InvalidFaceMetadata);
    }

    let mut fvar = None;
    for index in 0..table_count {
        let record = sfnt_offset + SFNT_HEADER_SIZE + index * TABLE_RECORD_SIZE;
        if data
            .get(record..record + 4)
            .is_some_and(|tag| tag == b"fvar")
        {
            if fvar.is_some() {
                return Err(FontServiceError::InvalidFaceMetadata);
            }
            let offset = read_u32(data, record + 8)? as usize;
            let length = read_u32(data, record + 12)? as usize;
            let end = offset
                .checked_add(length)
                .ok_or(FontServiceError::InvalidFaceMetadata)?;
            if end > data.len() {
                return Err(FontServiceError::InvalidFaceMetadata);
            }
            fvar = Some((offset, length));
        }
    }

    let Some((offset, length)) = fvar else {
        return Ok(Vec::new());
    };
    if length < FVAR_HEADER_SIZE {
        return Err(FontServiceError::InvalidFaceMetadata);
    }

    let major = read_u16(data, offset)?;
    let minor = read_u16(data, offset + 2)?;
    if major != 1 || minor != 0 {
        return Err(FontServiceError::InvalidFaceMetadata);
    }

    let axes_offset = read_u16(data, offset + 4)? as usize;
    let axis_count = read_u16(data, offset + 8)? as usize;
    let axis_size = read_u16(data, offset + 10)? as usize;
    let instance_count = read_u16(data, offset + 12)? as usize;
    let instance_size = read_u16(data, offset + 14)? as usize;
    if axis_count > MAX_AXES || axis_size < FVAR_AXIS_RECORD_MIN_SIZE {
        return Err(FontServiceError::InvalidFaceMetadata);
    }

    let axes_start = offset
        .checked_add(axes_offset)
        .ok_or(FontServiceError::InvalidFaceMetadata)?;
    let axes_bytes = axis_count
        .checked_mul(axis_size)
        .ok_or(FontServiceError::InvalidFaceMetadata)?;
    let axes_end = axes_start
        .checked_add(axes_bytes)
        .ok_or(FontServiceError::InvalidFaceMetadata)?;
    let table_end = offset
        .checked_add(length)
        .ok_or(FontServiceError::InvalidFaceMetadata)?;
    let minimum_instance_size = 4_usize
        .checked_add(
            axis_count
                .checked_mul(4)
                .ok_or(FontServiceError::InvalidFaceMetadata)?,
        )
        .ok_or(FontServiceError::InvalidFaceMetadata)?;
    if axes_start < offset + FVAR_HEADER_SIZE
        || axes_end > table_end
        || table_end > data.len()
        || (instance_count > 0 && instance_size < minimum_instance_size)
    {
        return Err(FontServiceError::InvalidFaceMetadata);
    }
    let instances_start = axes_end;
    let instances_bytes = instance_count
        .checked_mul(instance_size)
        .ok_or(FontServiceError::InvalidFaceMetadata)?;
    let instances_end = instances_start
        .checked_add(instances_bytes)
        .ok_or(FontServiceError::InvalidFaceMetadata)?;
    if instances_end > table_end {
        return Err(FontServiceError::InvalidFaceMetadata);
    }

    let mut axes = Vec::with_capacity(axis_count);
    for index in 0..axis_count {
        let record = axes_start + index * axis_size;
        let mut tag = [0_u8; 4];
        tag.copy_from_slice(
            data.get(record..record + 4)
                .ok_or(FontServiceError::InvalidFaceMetadata)?,
        );
        let axis = FontVariationAxis {
            tag,
            minimum: read_i32(data, record + 4)?,
            default: read_i32(data, record + 8)?,
            maximum: read_i32(data, record + 12)?,
        };
        if !axis.is_valid()
            || axes
                .iter()
                .any(|existing: &FontVariationAxis| existing.tag == tag)
        {
            return Err(FontServiceError::InvalidFaceMetadata);
        }
        axes.push(axis);
    }

    Ok(axes)
}

fn face_offset(data: &[u8], face_index: u32) -> FontServiceResult<usize> {
    let signature = data
        .get(0..4)
        .ok_or(FontServiceError::InvalidFaceMetadata)?;
    if signature == b"ttcf" {
        let count = read_u32(data, 8)? as usize;
        let index =
            usize::try_from(face_index).map_err(|_| FontServiceError::InvalidFaceMetadata)?;
        if index >= count || count > 4096 {
            return Err(FontServiceError::InvalidFaceMetadata);
        }
        let offset_position = 12_usize
            .checked_add(
                index
                    .checked_mul(4)
                    .ok_or(FontServiceError::InvalidFaceMetadata)?,
            )
            .ok_or(FontServiceError::InvalidFaceMetadata)?;
        let offset = read_u32(data, offset_position)? as usize;
        if data.get(offset..offset + SFNT_HEADER_SIZE).is_none() {
            return Err(FontServiceError::InvalidFaceMetadata);
        }
        Ok(offset)
    } else if face_index == 0
        && (signature == b"\0\x01\0\0"
            || signature == b"OTTO"
            || signature == b"true"
            || signature == b"typ1")
    {
        Ok(0)
    } else {
        Err(FontServiceError::InvalidFaceMetadata)
    }
}

fn read_u16(data: &[u8], offset: usize) -> FontServiceResult<u16> {
    let bytes = data
        .get(
            offset
                ..offset
                    .checked_add(2)
                    .ok_or(FontServiceError::InvalidFaceMetadata)?,
        )
        .ok_or(FontServiceError::InvalidFaceMetadata)?;
    Ok(u16::from_be_bytes([bytes[0], bytes[1]]))
}

fn read_u32(data: &[u8], offset: usize) -> FontServiceResult<u32> {
    let bytes = data
        .get(
            offset
                ..offset
                    .checked_add(4)
                    .ok_or(FontServiceError::InvalidFaceMetadata)?,
        )
        .ok_or(FontServiceError::InvalidFaceMetadata)?;
    Ok(u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
}

fn read_i32(data: &[u8], offset: usize) -> FontServiceResult<i32> {
    let bytes = data
        .get(
            offset
                ..offset
                    .checked_add(4)
                    .ok_or(FontServiceError::InvalidFaceMetadata)?,
        )
        .ok_or(FontServiceError::InvalidFaceMetadata)?;
    Ok(i32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_font(axis_tag: &[u8; 4], minimum: i32, default: i32, maximum: i32) -> Vec<u8> {
        let mut data = vec![0_u8; 12 + 16 + FVAR_HEADER_SIZE + FVAR_AXIS_RECORD_MIN_SIZE];
        data[0..4].copy_from_slice(b"\0\x01\0\0");
        data[4..6].copy_from_slice(&1_u16.to_be_bytes());
        data[12..16].copy_from_slice(b"fvar");
        data[20..24].copy_from_slice(&28_u32.to_be_bytes());
        data[24..28].copy_from_slice(&36_u32.to_be_bytes());
        data[28..30].copy_from_slice(&1_u16.to_be_bytes());
        data[30..32].copy_from_slice(&0_u16.to_be_bytes());
        data[32..34].copy_from_slice(&(FVAR_HEADER_SIZE as u16).to_be_bytes());
        data[36..38].copy_from_slice(&1_u16.to_be_bytes());
        data[38..40].copy_from_slice(&(FVAR_AXIS_RECORD_MIN_SIZE as u16).to_be_bytes());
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
}

#[cfg(test)]
mod additional_tests {
    use super::*;

    fn test_font() -> Vec<u8> {
        let mut data = vec![0_u8; 12 + 16 + FVAR_HEADER_SIZE + FVAR_AXIS_RECORD_MIN_SIZE];
        data[0..4].copy_from_slice(b"\0\x01\0\0");
        data[4..6].copy_from_slice(&1_u16.to_be_bytes());
        data[12..16].copy_from_slice(b"fvar");
        data[20..24].copy_from_slice(&28_u32.to_be_bytes());
        data[24..28].copy_from_slice(&36_u32.to_be_bytes());
        data[28..30].copy_from_slice(&1_u16.to_be_bytes());
        data[32..34].copy_from_slice(&(FVAR_HEADER_SIZE as u16).to_be_bytes());
        data[36..38].copy_from_slice(&1_u16.to_be_bytes());
        data[38..40].copy_from_slice(&(FVAR_AXIS_RECORD_MIN_SIZE as u16).to_be_bytes());
        data[44..48].copy_from_slice(b"wght");
        data[48..52].copy_from_slice(&(100_i32 << 16).to_be_bytes());
        data[52..56].copy_from_slice(&(400_i32 << 16).to_be_bytes());
        data[56..60].copy_from_slice(&(900_i32 << 16).to_be_bytes());
        data
    }

    #[test]
    fn rejects_truncated_variation_instance_records() {
        let mut data = test_font();
        data[40..42].copy_from_slice(&1_u16.to_be_bytes());
        data[42..44].copy_from_slice(&8_u16.to_be_bytes());
        assert_eq!(
            read_variation_axes(&data, 0).unwrap_err(),
            FontServiceError::InvalidFaceMetadata
        );
    }

    #[test]
    fn rejects_duplicate_variation_axis_tags() {
        let mut data = vec![0_u8; 12 + 16 + FVAR_HEADER_SIZE + 2 * FVAR_AXIS_RECORD_MIN_SIZE];
        data[0..4].copy_from_slice(b"\0\x01\0\0");
        data[4..6].copy_from_slice(&1_u16.to_be_bytes());
        data[12..16].copy_from_slice(b"fvar");
        data[20..24].copy_from_slice(&28_u32.to_be_bytes());
        data[24..28].copy_from_slice(&56_u32.to_be_bytes());
        data[28..30].copy_from_slice(&1_u16.to_be_bytes());
        data[32..34].copy_from_slice(&(FVAR_HEADER_SIZE as u16).to_be_bytes());
        data[36..38].copy_from_slice(&2_u16.to_be_bytes());
        data[38..40].copy_from_slice(&(FVAR_AXIS_RECORD_MIN_SIZE as u16).to_be_bytes());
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
}
