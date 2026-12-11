// SPDX-License-Identifier: GPL-3.0-or-later
// AureaOS — DRM EDID inspection

//! Bounded validation and extraction of monitor identity fields from EDID.

/// Parsed, validated EDID metadata. Raw bytes are retained for later
/// fingerprinting by the color domain; this type is not a persistent ID.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EdidInfo {
    raw: Vec<u8>,
    manufacturer: [u8; 3],
    product_code: u16,
    numeric_serial: u32,
    monitor_name: Option<String>,
    serial_number: Option<String>,
}

impl EdidInfo {
    /// Parses a base EDID block and all declared extension blocks.
    /// Invalid lengths, headers, extension counts, or checksums are rejected.
    pub fn parse(bytes: &[u8]) -> Option<Self> {
        const HEADER: [u8; 8] = [0x00, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0x00];
        if bytes.len() < 128 || !bytes.len().is_multiple_of(128) || bytes.len() > 32 * 128 {
            return None;
        }
        if bytes[..8] != HEADER {
            return None;
        }
        let expected_blocks = usize::from(bytes[126]).checked_add(1)?;
        if bytes.len() != expected_blocks * 128 {
            return None;
        }
        if bytes
            .as_chunks::<128>()
            .0
            .iter()
            .any(|block| block.iter().fold(0_u8, |sum, byte| sum.wrapping_add(*byte)) != 0)
        {
            return None;
        }

        let encoded_vendor = u16::from_be_bytes([bytes[8], bytes[9]]);
        let vendor = [
            ((encoded_vendor >> 10) & 0x1f) as u8,
            ((encoded_vendor >> 5) & 0x1f) as u8,
            (encoded_vendor & 0x1f) as u8,
        ];
        if vendor.iter().any(|value| *value == 0 || *value > 26) {
            return None;
        }

        let mut info = Self {
            raw: bytes.to_vec(),
            manufacturer: [
                vendor[0] + b'A' - 1,
                vendor[1] + b'A' - 1,
                vendor[2] + b'A' - 1,
            ],
            product_code: u16::from_le_bytes([bytes[10], bytes[11]]),
            numeric_serial: u32::from_le_bytes([bytes[12], bytes[13], bytes[14], bytes[15]]),
            monitor_name: None,
            serial_number: None,
        };
        for descriptor in bytes[54..126].as_chunks::<18>().0 {
            if descriptor[..3] != [0, 0, 0] || descriptor[4] != 0 {
                continue;
            }
            let value = String::from_utf8_lossy(&descriptor[5..18])
                .trim_matches(|character: char| {
                    character == '\0' || character.is_ascii_whitespace()
                })
                .to_owned();
            if value.is_empty() {
                continue;
            }
            match descriptor[3] {
                0xfc => info.monitor_name = Some(value),
                0xff => info.serial_number = Some(value),
                _ => {}
            }
        }
        Some(info)
    }

    /// Returns the exact validated EDID bytes for domain-level fingerprinting.
    pub fn raw(&self) -> &[u8] {
        &self.raw
    }
    pub fn manufacturer(&self) -> [u8; 3] {
        self.manufacturer
    }
    pub fn product_code(&self) -> u16 {
        self.product_code
    }
    pub fn numeric_serial(&self) -> u32 {
        self.numeric_serial
    }
    pub fn monitor_name(&self) -> Option<&str> {
        self.monitor_name.as_deref()
    }
    pub fn serial_number(&self) -> Option<&str> {
        self.serial_number.as_deref()
    }

    /// Returns the physical dimensions declared by the base EDID block.
    ///
    /// EDID stores these values in centimetres at bytes 21 and 22. Zero means
    /// that the monitor did not provide a usable physical size; no dimensions
    /// are inferred from the pixel mode or connector type.
    pub fn physical_size_mm(&self) -> Option<(u32, u32)> {
        let width_cm = u32::from(*self.raw.get(21)?);
        let height_cm = u32::from(*self.raw.get(22)?);

        if width_cm == 0 || height_cm == 0 {
            return None;
        }

        Some((width_cm * 10, height_cm * 10))
    }

    /// Returns the EDID chromaticity coordinates in 1/1024 units.
    ///
    /// Entries are red, green, blue, and white point respectively. These are
    /// sink declarations, not measurements of the active GPU output or proof
    /// that a color transform is applied. An all-zero set is unspecified.
    pub fn chromaticity_coordinates_1024(&self) -> Option<[(u16, u16); 4]> {
        let low_rg = self.raw[25];
        let low_bw = self.raw[26];
        let high = &self.raw[27..35];
        let coordinates = [
            (
                (u16::from(high[0]) << 2) | u16::from((low_rg >> 6) & 0x03),
                (u16::from(high[1]) << 2) | u16::from((low_rg >> 4) & 0x03),
            ),
            (
                (u16::from(high[2]) << 2) | u16::from((low_rg >> 2) & 0x03),
                (u16::from(high[3]) << 2) | u16::from(low_rg & 0x03),
            ),
            (
                (u16::from(high[4]) << 2) | u16::from((low_bw >> 6) & 0x03),
                (u16::from(high[5]) << 2) | u16::from((low_bw >> 4) & 0x03),
            ),
            (
                (u16::from(high[6]) << 2) | u16::from((low_bw >> 2) & 0x03),
                (u16::from(high[7]) << 2) | u16::from(low_bw & 0x03),
            ),
        ];
        coordinates
            .iter()
            .any(|(x, y)| *x != 0 || *y != 0)
            .then_some(coordinates)
    }

    /// Converts the monitor's EDID declaration into the public sink-only
    /// capability model. This is metadata for display settings, not proof that
    /// the active GPU and KMS link can transmit an HDR signal.
    pub fn advertised_display_hdr_capabilities(
        &self,
    ) -> Option<aurea_desktop_api::display::DisplayHdrCapabilities> {
        let sink = self.hdr_capabilities();
        let has_declaration = sink.supports_bt2020()
            || sink.supports_pq()
            || sink.supports_hlg()
            || sink.supports_static_metadata_type_1()
            || sink.max_luminance_millinit().is_some()
            || sink.max_frame_average_luminance_millinit().is_some()
            || sink.min_luminance_millinit().is_some();

        has_declaration.then_some(aurea_desktop_api::display::DisplayHdrCapabilities {
            supports_bt2020: sink.supports_bt2020(),
            supports_pq: sink.supports_pq(),
            supports_hlg: sink.supports_hlg(),
            supports_scrgb: false,
            supports_static_metadata: sink.supports_static_metadata_type_1(),
            min_luminance_millinit: sink.min_luminance_millinit(),
            max_luminance_millinit: sink.max_luminance_millinit(),
            max_frame_average_luminance_millinit: sink.max_frame_average_luminance_millinit(),
        })
    }

    /// Returns CTA-861 HDR sink capabilities parsed from this validated EDID.
    pub fn hdr_capabilities(&self) -> super::edid_hdr::EdidHdrCapabilities {
        super::edid_hdr::EdidHdrCapabilities::parse(&self.raw)
    }

    /// A serial is useful evidence, but never sufficient by itself to identify
    /// a physical monitor or authorize automatic profile assignment.
    pub fn has_serial_evidence(&self) -> bool {
        self.numeric_serial != 0 || self.serial_number.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::EdidInfo;

    fn valid_edid(width_cm: u8, height_cm: u8) -> [u8; 128] {
        let mut bytes = [0_u8; 128];
        bytes[..8].copy_from_slice(&[0x00, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0x00]);
        // Valid three-letter manufacturer code: ABC.
        let vendor = (1_u16 << 10) | (2_u16 << 5) | 3_u16;
        bytes[8..10].copy_from_slice(&vendor.to_be_bytes());
        bytes[21] = width_cm;
        bytes[22] = height_cm;
        bytes[127] = 0_u8.wrapping_sub(
            bytes[..127]
                .iter()
                .fold(0_u8, |sum, byte| sum.wrapping_add(*byte)),
        );
        bytes
    }

    #[test]
    fn reports_edid_physical_size_in_millimetres() {
        let edid = EdidInfo::parse(&valid_edid(60, 34)).unwrap();
        assert_eq!(edid.physical_size_mm(), Some((600, 340)));
    }

    #[test]
    fn leaves_unspecified_edid_physical_size_unknown() {
        let edid = EdidInfo::parse(&valid_edid(0, 34)).unwrap();
        assert_eq!(edid.physical_size_mm(), None);
    }

    #[test]
    fn decodes_edid_chromaticity_coordinates() {
        let mut bytes = valid_edid(60, 34);
        // High eight bits plus packed low two bits for each x/y coordinate.
        bytes[25] = 0b01_10_11_00;
        bytes[26] = 0b00_01_10_11;
        bytes[27..35].copy_from_slice(&[0x30, 0x31, 0x32, 0x33, 0x34, 0x35, 0x36, 0x37]);
        bytes[127] = 0_u8.wrapping_sub(
            bytes[..127]
                .iter()
                .fold(0_u8, |sum, byte| sum.wrapping_add(*byte)),
        );
        let edid = EdidInfo::parse(&bytes).unwrap();
        assert_eq!(
            edid.chromaticity_coordinates_1024(),
            Some([(0xC1, 0xC6), (0xCB, 0xCC), (0xD0, 0xD5), (0xDA, 0xDF)])
        );
    }

    #[test]
    fn leaves_unspecified_chromaticity_unknown() {
        let edid = EdidInfo::parse(&valid_edid(60, 34)).unwrap();
        assert_eq!(edid.chromaticity_coordinates_1024(), None);
    }
}
