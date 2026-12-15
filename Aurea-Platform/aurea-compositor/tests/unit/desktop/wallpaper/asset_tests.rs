// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-Platform/aurea-compositor/src/desktop/wallpaper/asset.rs.
use super::{WallpaperAsset, WallpaperAssetError, WallpaperFormat, detect_format};

    #[test]
    fn default_wallpaper_is_owned_and_identified_as_jpeg() {
        let wallpaper = WallpaperAsset::default_wallpaper().unwrap();
        assert_eq!(wallpaper.id(), "aureaos-blue-flow");
        assert_eq!(wallpaper.format(), WallpaperFormat::Jpeg);
        assert!(wallpaper.bytes().len() > 1024);
        assert!(wallpaper.dimensions().is_some());
    }

    #[test]
    fn detects_supported_formats_from_signatures() {
        assert_eq!(
            detect_format(b"\x89PNG\r\n\x1A\n"),
            Some(WallpaperFormat::Png)
        );
        assert_eq!(detect_format(b"BM"), Some(WallpaperFormat::Bmp));
        assert_eq!(detect_format(b"II*\0"), Some(WallpaperFormat::Tiff));
        assert_eq!(detect_format(b"RIFF0000WEBP"), Some(WallpaperFormat::WebP));
        assert_eq!(detect_format(&ftyp(b"heic")), None);
        assert_eq!(detect_format(&ftyp(b"avif")), Some(WallpaperFormat::Avif));
    }

    fn ftyp(brand: &[u8; 4]) -> Vec<u8> {
        let mut bytes = Vec::from(16u32.to_be_bytes());
        bytes.extend_from_slice(b"ftyp");
        bytes.extend_from_slice(brand);
        bytes.extend_from_slice(&0u32.to_be_bytes());
        bytes
    }

    #[test]
    fn rejects_empty_and_unknown_inputs() {
        assert_eq!(
            WallpaperAsset::from_bytes("test", Vec::new()).unwrap_err(),
            WallpaperAssetError::EmptyInput
        );
        assert_eq!(
            WallpaperAsset::from_bytes("test", b"unknown".to_vec()).unwrap_err(),
            WallpaperAssetError::UnsupportedFormat
        );
    }

    #[test]
    fn rejects_empty_identifiers() {
        assert_eq!(
            WallpaperAsset::from_bytes("", b"BM".to_vec()).unwrap_err(),
            WallpaperAssetError::EmptyId
        );
    }
