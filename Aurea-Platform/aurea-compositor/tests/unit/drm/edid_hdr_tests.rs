// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-Platform/aurea-compositor/src/drm/edid_hdr.rs.
use super::EdidHdrCapabilities;

    const CTA_TAG: u8 = 0x02;

    fn edid_with_cta(blocks: &[(u8, &[u8])]) -> Vec<u8> {
        let mut edid = vec![0_u8; 256];
        edid[..8].copy_from_slice(&[0x00, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0x00]);
        // Valid "DEL" manufacturer code.
        let vendor = (4_u16 << 10) | (5_u16 << 5) | 12_u16;
        edid[8..10].copy_from_slice(&vendor.to_be_bytes());
        edid[126] = 1;

        let extension = &mut edid[128..256];
        extension[0] = CTA_TAG;
        extension[1] = 3;
        let mut cursor = 4;
        for (tag, payload) in blocks {
            extension[cursor] = (tag << 5) | payload.len() as u8;
            cursor += 1;
            extension[cursor..cursor + payload.len()].copy_from_slice(payload);
            cursor += payload.len();
        }
        extension[2] = cursor as u8;

        for block_start in [0, 128] {
            let checksum = edid[block_start..block_start + 127]
                .iter()
                .fold(0_u8, |sum, byte| sum.wrapping_add(*byte));
            edid[block_start + 127] = 0_u8.wrapping_sub(checksum);
        }
        edid
    }

    fn hdr_edid() -> Vec<u8> {
        edid_with_cta(&[
            (7, &[0x05, 0xc0, 0x00]),
            (7, &[0x06, 0x0c, 0x01, 0x64, 0x40, 0x20]),
        ])
    }

    #[test]
    fn detects_bt2020_pq_hlg_and_static_metadata() {
        let parsed = EdidHdrCapabilities::parse(&hdr_edid());
        assert!(parsed.supports_bt2020_rgb());
        assert!(parsed.supports_bt2020_ycc());
        assert!(parsed.supports_pq());
        assert!(parsed.supports_hlg());
        assert!(parsed.supports_static_metadata_type_1());
    }

    #[test]
    fn decodes_optional_luminance_values() {
        let parsed = EdidHdrCapabilities::parse(&hdr_edid());
        assert!(parsed.max_luminance_millinit().is_some());
        assert!(parsed.max_frame_average_luminance_millinit().is_some());
        assert!(parsed.min_luminance_millinit().is_some());
    }

    #[test]
    fn ignores_non_cta_extensions_and_unknown_extended_tags() {
        let mut edid = hdr_edid();
        edid[128] = 0x70;
        let parsed = EdidHdrCapabilities::parse(&edid);
        assert!(!parsed.supports_pq());
        assert!(!parsed.supports_bt2020());
    }

    #[test]
    fn malformed_data_block_does_not_read_past_collection() {
        let mut edid = hdr_edid();
        edid[132] = (7 << 5) | 31;
        let checksum = edid[128..255]
            .iter()
            .fold(0_u8, |sum, byte| sum.wrapping_add(*byte));
        edid[255] = 0_u8.wrapping_sub(checksum);
        let parsed = EdidHdrCapabilities::parse(&edid);
        assert!(!parsed.supports_pq());
        assert!(!parsed.supports_bt2020());
    }

    #[test]
    fn rejects_edid_with_invalid_checksum() {
        let mut edid = hdr_edid();
        edid[200] ^= 0x01;
        let parsed = EdidHdrCapabilities::parse(&edid);
        assert!(!parsed.supports_pq());
        assert!(!parsed.supports_bt2020());
    }

    #[test]
    fn missing_hdr_metadata_does_not_imply_hdr_support() {
        let edid = edid_with_cta(&[(7, &[0x05, 0x80, 0x00])]);
        let parsed = EdidHdrCapabilities::parse(&edid);
        assert!(parsed.supports_bt2020());
        assert!(!parsed.supports_pq());
        assert!(!parsed.supports_hlg());
    }
