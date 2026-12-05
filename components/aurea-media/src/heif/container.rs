// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Defensive ISO-BMFF file-type inspection for still HEIF and AVIF images.

use crate::ImageFormat;

const FTYP: &[u8; 4] = b"ftyp";
const AVIF: &[u8; 4] = b"avif";
const AVIS: &[u8; 4] = b"avis";
const MSF1: &[u8; 4] = b"msf1";

/// Identifies AVIF still-image brands without invoking a codec.
///
/// Animated/sequence brands are rejected even when they appear only in the
/// compatible-brand list. HEIC/HEVC is deliberately not accepted on the
/// Fedora 45 base until a supported decoder is available in approved repos.
pub fn detect_container_format(bytes: &[u8]) -> Option<ImageFormat> {
    let brands = parse_ftyp_brands(bytes)?;
    if brands.iter().any(|brand| *brand == AVIS || *brand == MSF1) {
        return None;
    }
    if brands.iter().any(|brand| *brand == AVIF) {
        return Some(ImageFormat::Avif);
    }
    None
}

fn parse_ftyp_brands(bytes: &[u8]) -> Option<Vec<&[u8; 4]>> {
    if bytes.get(4..8)? != FTYP {
        return None;
    }
    let short_size = u32::from_be_bytes(bytes.get(0..4)?.try_into().ok()?);
    let (box_size, header_size) = match short_size {
        0 => (u64::try_from(bytes.len()).ok()?, 8usize),
        1 => (
            u64::from_be_bytes(bytes.get(8..16)?.try_into().ok()?),
            16usize,
        ),
        size => (u64::from(size), 8usize),
    };
    let available = u64::try_from(bytes.len()).ok()?;
    if box_size > available || box_size < u64::try_from(header_size + 8).ok()? {
        return None;
    }
    let box_end = usize::try_from(box_size).ok()?;
    let payload_len = box_end.checked_sub(header_size)?;
    if payload_len < 8 || (payload_len - 8) % 4 != 0 {
        return None;
    }
    let major: &[u8; 4] = bytes.get(header_size..header_size + 4)?.try_into().ok()?;
    let mut brands = vec![major];
    let mut offset = header_size.checked_add(8)?;
    while offset < box_end {
        let end = offset.checked_add(4)?;
        brands.push(bytes.get(offset..end)?.try_into().ok()?);
        offset = end;
    }
    Some(brands)
}

