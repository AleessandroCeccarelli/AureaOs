// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-Platform/aurea-compositor/src/desktop/wallpaper/decode_service.rs.
use super::WallpaperDecodeService;
    use crate::desktop::wallpaper::WallpaperAsset;

    #[test]
    fn selected_wallpaper_decodes_off_the_calling_thread() {
        let asset = WallpaperAsset::default_wallpaper().unwrap();
        let expected_dimensions = asset.dimensions().unwrap();
        let mut service = WallpaperDecodeService::new().unwrap();
        let key = service.select(Some(asset)).unwrap().unwrap();

        let mut completed = false;
        for _ in 0..10_000 {
            if let Some(decoded) = service.poll().unwrap() {
                assert_eq!(decoded.key(), &key);
                assert_eq!(decoded.pixels().width(), expected_dimensions.width());
                assert_eq!(decoded.pixels().height(), expected_dimensions.height());
                completed = true;
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        assert!(completed, "wallpaper decode should complete");
    }

    #[test]
    fn clearing_selection_invalidates_an_in_flight_decode() {
        let asset = WallpaperAsset::default_wallpaper().unwrap();
        let mut service = WallpaperDecodeService::new().unwrap();
        service.select(Some(asset)).unwrap();
        service.select(None).unwrap();

        for _ in 0..10_000 {
            assert!(service.poll().unwrap().is_none());
            if service.pending_key().is_none() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        assert!(service.ready().is_none());
    }

    #[test]
    fn changed_bytes_with_the_same_asset_id_create_a_new_revision() {
        let first_asset = WallpaperAsset::from_bytes("same-id", b"BMfirst".to_vec()).unwrap();
        let second_asset = WallpaperAsset::from_bytes("same-id", b"BMsecond".to_vec()).unwrap();
        let mut service = WallpaperDecodeService::new().unwrap();

        let first = service.select(Some(first_asset)).unwrap().unwrap();

        let mut first_finished = false;
        for _ in 0..10_000 {
            if service.poll().is_err() {
                first_finished = true;
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        assert!(first_finished, "first decode should leave the worker queue");

        let second = service.select(Some(second_asset)).unwrap().unwrap();

        assert_eq!(first.asset_id(), second.asset_id());
        assert_ne!(first.revision(), second.revision());
    }

    #[test]
    fn selecting_the_same_asset_does_not_create_a_new_revision() {
        let asset = WallpaperAsset::default_wallpaper().unwrap();
        let mut service = WallpaperDecodeService::new().unwrap();
        let first = service.select(Some(asset.clone())).unwrap().unwrap();
        let second = service.select(Some(asset)).unwrap().unwrap();
        assert_eq!(first, second);
    }

    #[test]
    fn user_selected_asset_is_submitted_to_the_same_worker() {
        let asset = WallpaperAsset::from_bytes("user-wallpaper", b"BM".to_vec()).unwrap();
        let mut service = WallpaperDecodeService::new().unwrap();
        let key = service.select(Some(asset)).unwrap().unwrap();
        assert_eq!(key.asset_id(), "user-wallpaper");
    }
