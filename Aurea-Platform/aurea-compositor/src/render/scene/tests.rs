// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Focused tests for immutable render-scene snapshots.

use super::*;

    use super::*;
    use crate::window_manager::WindowManager;

    #[test]
    fn active_locale_is_carried_into_the_immutable_render_scene() {
        let windows = WindowManager::new();
        let scene = RenderScene::from_window_manager(&windows).with_locale_tag("it-IT");
        assert_eq!(scene.locale(), Locale::Italian);

        let scene = scene.with_locale_tag("en-GB");
        assert_eq!(scene.locale(), Locale::EnglishUnitedKingdom);
    }

    #[test]
    fn default_named_cursor_is_present_in_the_scene_at_the_pointer_location() {
        let windows = WindowManager::new();
        let pointer = Point::<f64, Logical>::from((640.0, 360.0));
        let status = CursorImageStatus::default_named();

        let scene =
            RenderScene::from_window_manager(&windows).with_cursor(&status, Some(pointer), 1.0);

        assert_eq!(
            scene.native_cursor_location(),
            Some(cursor::default_cursor_origin(pointer))
        );
        assert_eq!(scene.native_cursor_pointer_location(), Some(pointer));
        assert_eq!(scene.native_cursor_asset(), Some("default"));
    }

    #[test]
    fn named_cursor_selection_is_carried_into_the_render_scene() {
        let windows = WindowManager::new();
        let pointer = Point::<f64, Logical>::from((640.0, 360.0));
        let status = CursorImageStatus::Named(smithay::input::pointer::CursorIcon::Help);

        let scene =
            RenderScene::from_window_manager(&windows).with_cursor(&status, Some(pointer), 1.0);

        assert_eq!(scene.native_cursor_asset(), Some("help"));
    }

    #[test]
    fn missing_pointer_location_does_not_create_a_cursor_rectangle() {
        let windows = WindowManager::new();
        let status = CursorImageStatus::default_named();

        let scene = RenderScene::from_window_manager(&windows).with_cursor(&status, None, 1.0);

        assert_eq!(scene.native_cursor_location(), None);
    }

    #[test]
    fn explicitly_hidden_cursor_is_not_rendered() {
        let windows = WindowManager::new();
        let pointer = Point::<f64, Logical>::from((640.0, 360.0));

        let scene = RenderScene::from_window_manager(&windows).with_cursor(
            &CursorImageStatus::Hidden,
            Some(pointer),
            1.0,
        );

        assert_eq!(scene.native_cursor_location(), None);
        assert_eq!(scene.native_cursor_pointer_location(), None);
        assert_eq!(scene.native_cursor_asset(), None);
    }

