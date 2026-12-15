// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-Platform/aurea-compositor/src/input/xcursor_file.rs.
use super::*;

    fn fixture(width: u32, height: u32, hotspot: (u32, u32), argb: &[u32]) -> Vec<u8> {
        let mut bytes = Vec::new();
        bytes.extend_from_slice(FILE_MAGIC);
        bytes.extend_from_slice(&(FILE_HEADER_BYTES as u32).to_le_bytes());
        bytes.extend_from_slice(&(0x0001_0000_u32).to_le_bytes());
        bytes.extend_from_slice(&1_u32.to_le_bytes());
        bytes.extend_from_slice(&IMAGE_CHUNK_TYPE.to_le_bytes());
        bytes.extend_from_slice(&32_u32.to_le_bytes());
        bytes.extend_from_slice(&(28_u32).to_le_bytes());
        bytes.extend_from_slice(&(IMAGE_HEADER_BYTES as u32).to_le_bytes());
        bytes.extend_from_slice(&IMAGE_CHUNK_TYPE.to_le_bytes());
        bytes.extend_from_slice(&1_u32.to_le_bytes()); // subtype
        bytes.extend_from_slice(&1_u32.to_le_bytes()); // image version
        bytes.extend_from_slice(&width.to_le_bytes());
        bytes.extend_from_slice(&height.to_le_bytes());
        bytes.extend_from_slice(&hotspot.0.to_le_bytes());
        bytes.extend_from_slice(&hotspot.1.to_le_bytes());
        bytes.extend_from_slice(&125_u32.to_le_bytes());
        for pixel in argb {
            bytes.extend_from_slice(&pixel.to_le_bytes());
        }
        bytes
    }

    #[test]
    fn decodes_argb_pixels_and_preserves_hotspot_and_delay() {
        let bytes = fixture(1, 1, (0, 0), &[0x7f12_34a5]);
        let frames = decode_xcursor(&bytes).unwrap();
        assert_eq!(frames.len(), 1);
        assert_eq!((frames[0].width, frames[0].height), (1, 1));
        assert_eq!((frames[0].hotspot_x, frames[0].hotspot_y), (0, 0));
        assert_eq!(frames[0].delay_ms, 125);
        assert_eq!(frames[0].rgba8, [0x12, 0x34, 0xa5, 0x7f]);
    }

    #[test]
    fn rejects_invalid_magic_and_truncated_payloads() {
        assert_eq!(
            decode_xcursor(b"nope________________").unwrap_err(),
            XcursorFileError::InvalidMagic
        );
        let mut bytes = fixture(1, 1, (0, 0), &[0xff00_0000]);
        bytes.pop();
        assert_eq!(
            decode_xcursor(&bytes).unwrap_err(),
            XcursorFileError::Truncated
        );
    }

    #[test]
    fn rejects_hotspots_outside_the_image() {
        let bytes = fixture(1, 1, (1, 0), &[0xff00_0000]);
        assert_eq!(
            decode_xcursor(&bytes).unwrap_err(),
            XcursorFileError::InvalidHotspot
        );
    }

    #[test]
    fn rejects_images_larger_than_the_cursor_limit() {
        let bytes = fixture(257, 1, (0, 0), &[]);
        assert_eq!(
            decode_xcursor(&bytes).unwrap_err(),
            XcursorFileError::InvalidDimensions
        );
    }
