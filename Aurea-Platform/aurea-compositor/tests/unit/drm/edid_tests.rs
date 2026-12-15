// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-Platform/aurea-compositor/src/drm/edid.rs.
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
