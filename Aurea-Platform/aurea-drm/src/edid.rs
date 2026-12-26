// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Validated base-block EDID identity extraction.
//!
//! This module is pure: it performs no sysfs or DRM I/O and does not infer a
//! connector path. Callers must obtain the bytes from the active connector's
//! EDID property and associate the result with that exact connector.

/// Identity fields decoded from a checksum-valid EDID base block.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EdidIdentity {
    manufacturer: [u8; 3],
    product_code: u16,
    serial: Option<String>,
}

impl EdidIdentity {
    pub const fn manufacturer(&self) -> [u8; 3] {
        self.manufacturer
    }
    pub const fn product_code(&self) -> u16 {
        self.product_code
    }
    pub fn serial(&self) -> Option<&str> {
        self.serial.as_deref()
    }
}

/// Why an EDID base block cannot be used as identity evidence.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EdidIdentityError {
    Truncated,
    InvalidHeader,
    InvalidChecksum,
    InvalidManufacturer,
}

const HEADER: [u8; 8] = [0x00, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0x00];

fn manufacturer_code(raw: u16) -> Result<[u8; 3], EdidIdentityError> {
    let values = [
        ((raw >> 10) & 0x1f) as u8,
        ((raw >> 5) & 0x1f) as u8,
        (raw & 0x1f) as u8,
    ];
    if values.iter().any(|value| !(1..=26).contains(value)) {
        return Err(EdidIdentityError::InvalidManufacturer);
    }
    Ok(values.map(|value| b'A' + value - 1))
}

/// Extracts manufacturer, product code and a usable unit serial from EDID.
///
/// The base-block checksum and header are mandatory. A non-zero numeric
/// serial is preferred; otherwise a printable monitor serial descriptor
/// (tag 0xff) is used when present. Zero/blank serials remain model-only.
pub fn parse_edid_identity(bytes: &[u8]) -> Result<EdidIdentity, EdidIdentityError> {
    if bytes.len() < 128 {
        return Err(EdidIdentityError::Truncated);
    }
    if bytes[..8] != HEADER {
        return Err(EdidIdentityError::InvalidHeader);
    }
    if bytes[..128]
        .iter()
        .fold(0_u8, |sum, byte| sum.wrapping_add(*byte))
        != 0
    {
        return Err(EdidIdentityError::InvalidChecksum);
    }

    let manufacturer_raw = u16::from_be_bytes([bytes[8], bytes[9]]);
    let manufacturer = manufacturer_code(manufacturer_raw)?;
    let product_code = u16::from_le_bytes([bytes[10], bytes[11]]);
    let numeric_serial = u32::from_le_bytes([bytes[12], bytes[13], bytes[14], bytes[15]]);
    let serial = if numeric_serial != 0 {
        Some(numeric_serial.to_string())
    } else {
        bytes[54..126].chunks_exact(18).find_map(|descriptor| {
            if descriptor[0..3] != [0, 0, 0] || descriptor[3] != 0xff {
                return None;
            }
            let value = descriptor[5..18]
                .iter()
                .copied()
                .take_while(|byte| *byte != 0x0a && *byte != 0x00)
                .collect::<Vec<_>>();
            let value = String::from_utf8(value).ok()?;
            let value = value.trim().to_owned();
            (!value.is_empty()
                && value
                    .bytes()
                    .all(|byte| byte.is_ascii_graphic() || byte == b' '))
            .then_some(value)
        })
    };

    Ok(EdidIdentity {
        manufacturer,
        product_code,
        serial,
    })
}

#[cfg(test)]
mod tests {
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
}
