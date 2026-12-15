// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-Platform/aurea-compositor/src/render/shm_buffer.rs.
use super::*;

    #[test]
    fn thumbnail_preserves_aspect_ratio_and_bounds_pixel_storage() {
        let source = ShmBufferSnapshot::from_rgba8(
            4,
            2,
            vec![
                255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 255, 255, 0, 255, 10, 20, 30, 255,
                40, 50, 60, 255, 70, 80, 90, 255, 100, 110, 120, 255,
            ],
        )
        .unwrap();

        let thumbnail = source.thumbnail(2, 2).unwrap();
        assert_eq!((thumbnail.width(), thumbnail.height()), (2, 1));
        assert_eq!(thumbnail.pixels(), &[255, 0, 0, 255, 0, 0, 255, 255]);
    }

    #[test]
    fn thumbnail_rejects_zero_sized_bounds() {
        let source = ShmBufferSnapshot::from_rgba8(1, 1, vec![1, 2, 3, 255]).unwrap();
        assert_eq!(
            source.thumbnail(0, 10).unwrap_err(),
            ShmBufferError::InvalidDimensions
        );
    }

    #[test]
    fn accepts_tightly_packed_buffer() {
        let layout = ValidatedLayout::new(0, 4, 2, 16, 32).unwrap();
        assert_eq!(layout.row_bytes, 16);
        assert_eq!(layout.packed_len, 32);
    }

    #[test]
    fn accepts_padding_between_rows() {
        let layout = ValidatedLayout::new(8, 2, 2, 12, 32).unwrap();
        assert_eq!(layout.offset, 8);
        assert_eq!(layout.row_bytes, 8);
        assert_eq!(layout.packed_len, 16);
    }

    #[test]
    fn rejects_non_positive_dimensions_and_negative_offset() {
        assert_eq!(
            ValidatedLayout::new(0, 0, 1, 4, 4).unwrap_err(),
            ShmBufferError::InvalidDimensions
        );
        assert_eq!(
            ValidatedLayout::new(-1, 1, 1, 4, 4).unwrap_err(),
            ShmBufferError::InvalidDimensions
        );
    }

    #[test]
    fn rejects_stride_shorter_than_a_pixel_row() {
        assert_eq!(
            ValidatedLayout::new(0, 2, 1, 7, 8).unwrap_err(),
            ShmBufferError::InvalidStride
        );
    }

    #[test]
    fn rejects_pool_ranges_that_end_before_the_last_pixel() {
        assert_eq!(
            ValidatedLayout::new(4, 2, 2, 8, 19).unwrap_err(),
            ShmBufferError::OutOfBounds
        );
    }

    #[test]
    fn accepts_snapshot_at_the_memory_limit() {
        let layout = ValidatedLayout::new(0, 8192, 8192, 32768, usize::MAX)
            .expect("a snapshot exactly at the configured limit should be accepted");

        assert_eq!(layout.packed_len, MAX_SHM_SNAPSHOT_BYTES);
    }

    #[test]
    fn rejects_snapshots_above_the_memory_limit() {
        assert_eq!(
            ValidatedLayout::new(0, 8193, 8192, 32772, usize::MAX).unwrap_err(),
            ShmBufferError::SnapshotTooLarge
        );
    }

    #[test]
    fn rejects_stride_conversion_overflow_and_negative_stride() {
        assert_eq!(
            ValidatedLayout::new(0, 1, 1, -1, 4).unwrap_err(),
            ShmBufferError::InvalidStride
        );
    }

    #[test]
    fn rejects_zero_height() {
        assert_eq!(
            ValidatedLayout::new(0, 1, 0, 4, 4).unwrap_err(),
            ShmBufferError::InvalidDimensions
        );
    }

    #[test]
    fn rejects_offset_beyond_shared_memory_pool() {
        assert_eq!(
            ValidatedLayout::new(8, 1, 1, 4, 8).unwrap_err(),
            ShmBufferError::OutOfBounds
        );
    }

    #[test]
    fn rejects_stride_smaller_than_wide_pixel_row() {
        assert_eq!(
            ValidatedLayout::new(0, i32::MAX, 1, i32::MAX, usize::MAX).unwrap_err(),
            ShmBufferError::InvalidStride
        );
    }

    #[test]
    fn converts_argb8888_native_endian_pixels_to_rgba8_in_place() {
        let argb = 0x7f12_34a5_u32;
        let snapshot = ShmBufferSnapshot {
            width: 1,
            height: 1,
            format: ShmPixelFormat::Argb8888,
            pixels: argb.to_ne_bytes().to_vec(),
            content_fingerprint: None,
        };

        let converted = snapshot.into_rgba8();

        assert_eq!(converted.format(), ShmPixelFormat::Rgba8888);
        assert_eq!(converted.pixels(), &[0x12, 0x34, 0xa5, 0x7f]);
        assert_eq!(converted.pixels().len(), 4);
    }

    #[test]
    fn converts_xrgb8888_to_opaque_rgba8() {
        let xrgb = 0x0012_34a5_u32;
        let snapshot = ShmBufferSnapshot {
            width: 1,
            height: 1,
            format: ShmPixelFormat::Xrgb8888,
            pixels: xrgb.to_ne_bytes().to_vec(),
            content_fingerprint: None,
        };

        let converted = snapshot.into_rgba8();

        assert_eq!(converted.format(), ShmPixelFormat::Rgba8888);
        assert_eq!(converted.pixels(), &[0x12, 0x34, 0xa5, 0xff]);
    }

    #[test]
    fn rgba8_constructor_rejects_inconsistent_pixel_data() {
        assert_eq!(
            ShmBufferSnapshot::from_rgba8(2, 1, vec![0; 4]).unwrap_err(),
            ShmBufferError::InvalidPixelData
        );
    }

    #[test]
    fn rgba8_constructor_rejects_zero_dimensions() {
        assert_eq!(
            ShmBufferSnapshot::from_rgba8(0, 1, Vec::new()).unwrap_err(),
            ShmBufferError::InvalidDimensions
        );
    }

    #[test]
    fn rgba8_conversion_is_idempotent() {
        let snapshot = ShmBufferSnapshot {
            width: 1,
            height: 1,
            format: ShmPixelFormat::Rgba8888,
            pixels: vec![0x12, 0x34, 0xa5, 0x7f],
            content_fingerprint: None,
        };

        let converted = snapshot.into_rgba8();

        assert_eq!(converted.pixels(), &[0x12, 0x34, 0xa5, 0x7f]);
        assert_eq!(converted.format(), ShmPixelFormat::Rgba8888);
    }
