// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-Platform/aurea-compositor/src/gles/native_cursor.rs.
use super::{cache_key, cursor_geometry, frame_index_for_delays};
    use crate::{
        desktop::DesktopTheme,
        output::{DisplayOutput, OutputMode},
        render::RenderScene,
        renderer::RenderTarget,
        window_manager::WindowManager,
    };
    use smithay::{
        input::pointer::CursorImageStatus,
        utils::{Logical, Point},
    };

    fn scene(windows: &WindowManager) -> RenderScene<'_> {
        RenderScene::from_window_manager(windows).with_cursor(
            &CursorImageStatus::default_named(),
            Some(Point::<f64, Logical>::from((100.0, 80.0))),
            1.0,
        )
    }

    fn target(scale: u32) -> RenderTarget {
        let mode = OutputMode::new(1920, 1080, 60_000).unwrap();
        let output = DisplayOutput::new(1, "DP-1", vec![mode], mode, scale).unwrap();
        RenderTarget::from_output(&output, (0, 0)).unwrap()
    }

    #[test]
    fn cursor_names_cannot_escape_the_selected_theme_directory() {
        assert!(super::validate_cursor_name("left_ptr_watch").is_ok());
        assert!(super::validate_cursor_name("not-allowed").is_ok());
        assert!(super::validate_cursor_name("../outside").is_err());
        assert!(super::validate_cursor_name("nested/cursor").is_err());
        assert!(super::validate_cursor_name("").is_err());
        assert!(super::validate_cursor_name(&"a".repeat(129)).is_err());
    }

    #[test]
    fn cursor_file_reader_rejects_payloads_over_its_limit() {
        let oversized = std::io::Cursor::new(vec![0_u8; 9]);
        assert!(super::read_bounded_cursor_file(oversized, 8).is_err());

        let exact = std::io::Cursor::new(vec![0_u8; 8]);
        assert_eq!(super::read_bounded_cursor_file(exact, 8).unwrap().len(), 8);
    }

    #[test]
    fn cursor_animation_uses_xcursor_delays_and_wraps() {
        let delays = [100, 200, 300];
        assert_eq!(
            frame_index_for_delays(delays.iter().copied(), delays.len(), 0),
            0
        );
        assert_eq!(
            frame_index_for_delays(delays.iter().copied(), delays.len(), 99),
            0
        );
        assert_eq!(
            frame_index_for_delays(delays.iter().copied(), delays.len(), 100),
            1
        );
        assert_eq!(
            frame_index_for_delays(delays.iter().copied(), delays.len(), 299),
            1
        );
        assert_eq!(
            frame_index_for_delays(delays.iter().copied(), delays.len(), 300),
            2
        );
        assert_eq!(
            frame_index_for_delays(delays.iter().copied(), delays.len(), 599),
            2
        );
        assert_eq!(
            frame_index_for_delays(delays.iter().copied(), delays.len(), 600),
            0
        );
    }

    #[test]
    fn cursor_theme_and_raster_size_are_part_of_the_cache_key() {
        assert_ne!(
            cache_key("default", DesktopTheme::Light, 32),
            cache_key("default", DesktopTheme::Dark, 32)
        );
        assert_ne!(
            cache_key("default", DesktopTheme::Light, 32),
            cache_key("default", DesktopTheme::Light, 64)
        );
        assert_ne!(
            cache_key("default", DesktopTheme::Light, 32),
            cache_key("pointer", DesktopTheme::Light, 32)
        );
    }

    #[test]
    fn themed_cursor_uses_its_xcursor_hotspot() {
        let windows = WindowManager::new();
        let scene = scene(&windows);
        let (location, size) = cursor_geometry(&scene, &target(1), 64, 48, (12, 7)).unwrap();

        assert_eq!(location, (88.0, 73.0));
        assert_eq!((size.w, size.h), (64, 48));
    }

    #[test]
    fn hidpi_cursor_hotspot_is_converted_back_to_logical_coordinates() {
        let windows = WindowManager::new();
        let scene = scene(&windows);
        let (location, _) = cursor_geometry(&scene, &target(2), 64, 64, (20, 12)).unwrap();

        assert_eq!(location, (90.0, 74.0));
    }
