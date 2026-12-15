// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-Platform/aurea-compositor/src/window_manager/mod.rs.
use super::WindowManager;

    #[test]
    fn window_size_is_clamped_to_supported_bounds() {
        assert_eq!(WindowManager::bounded_window_size((1, 1)), (320, 240));
        assert_eq!(
            WindowManager::bounded_window_size((9000, 9000)),
            (3840, 2160)
        );
    }

    #[test]
    fn window_size_preserves_supported_dimensions() {
        assert_eq!(WindowManager::bounded_window_size((1280, 720)), (1280, 720));
    }
