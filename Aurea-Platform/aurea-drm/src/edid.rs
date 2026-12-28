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
#[path = "../tests/unit/edid_tests.rs"]
mod tests;
