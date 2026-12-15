// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-Platform/aurea-compositor/src/desktop/wallpaper/runtime.rs.
use super::WallpaperRuntime;
    use crate::desktop::wallpaper::WallpaperAsset;

    #[test]
    fn refresh_is_non_blocking_and_reuses_the_decoded_pixels() {
        let asset = WallpaperAsset::default_wallpaper().unwrap();
        let mut runtime = WallpaperRuntime::new();

        let mut decoded = None;
        for _ in 0..10_000 {
            if let Some(pixels) = runtime.refresh(Some(&asset)) {
                decoded = Some(pixels);
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(1));
        }

        let first = decoded.expect("wallpaper decode should complete");
        let second = runtime.refresh(Some(&asset)).unwrap();
        assert!(std::sync::Arc::ptr_eq(&first, &second));
    }

    #[test]
    fn invalid_user_wallpaper_falls_back_to_the_built_in_asset() {
        let invalid = WallpaperAsset::from_bytes("invalid-user-wallpaper", b"BM".to_vec())
            .expect("BMP signature is accepted before decoding");
        let expected = WallpaperAsset::default_wallpaper()
            .and_then(|asset| asset.dimensions())
            .expect("built-in wallpaper dimensions");

        let mut runtime = WallpaperRuntime::new();
        let mut decoded = None;
        for _ in 0..10_000 {
            if let Some(pixels) = runtime.refresh(Some(&invalid)) {
                decoded = Some(pixels);
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(1));
        }

        let pixels = decoded.expect("built-in wallpaper fallback should decode");
        assert_eq!(pixels.width(), expected.width());
        assert_eq!(pixels.height(), expected.height());
    }

    #[test]
    fn clearing_the_selection_releases_the_previous_pixel_buffer() {
        let asset = WallpaperAsset::default_wallpaper().unwrap();
        let mut runtime = WallpaperRuntime::new();

        for _ in 0..10_000 {
            if runtime.refresh(Some(&asset)).is_some() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(1));
        }

        assert!(runtime.pixels().is_some());
        assert!(runtime.refresh(None).is_none());
        assert!(runtime.pixels().is_none());
    }
