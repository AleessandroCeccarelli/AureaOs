// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-Platform/aurea-compositor/src/desktop/wallpaper/pixels.rs.
use super::{MAX_WALLPAPER_RGBA_BYTES, WallpaperPixels, WallpaperPixelsError};

    #[test]
    fn accepts_exact_rgba8_buffer() {
        let pixels = WallpaperPixels::new(2, 1, vec![0, 1, 2, 3, 4, 5, 6, 7]).unwrap();

        assert_eq!(pixels.width(), 2);
        assert_eq!(pixels.height(), 1);
        assert_eq!(pixels.byte_len(), 8);
    }

    #[test]
    fn rejects_wrong_buffer_length() {
        assert_eq!(
            WallpaperPixels::new(2, 1, vec![0; 7]).unwrap_err(),
            WallpaperPixelsError::InvalidByteLength
        );
    }

    #[test]
    fn rejects_zero_dimensions() {
        assert_eq!(
            WallpaperPixels::required_byte_len(0, 10).unwrap_err(),
            WallpaperPixelsError::ZeroDimensions
        );
    }

    #[test]
    fn rejects_images_over_the_memory_budget() {
        let width = u32::try_from(MAX_WALLPAPER_RGBA_BYTES / 4 + 1).unwrap();

        assert_eq!(
            WallpaperPixels::required_byte_len(width, 1).unwrap_err(),
            WallpaperPixelsError::MemoryLimitExceeded
        );
    }

    #[test]
    fn rejects_dimension_arithmetic_overflow() {
        assert_eq!(
            WallpaperPixels::required_byte_len(u32::MAX, u32::MAX).unwrap_err(),
            WallpaperPixelsError::DimensionsOverflow
        );
    }
