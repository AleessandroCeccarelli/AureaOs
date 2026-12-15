// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-Platform/aurea-compositor/src/render/text/font_set.rs.
use super::*;

    #[test]
    fn font_set_has_a_primary_face_and_ordered_fallbacks() {
        assert_eq!(FONT_PATHS.len(), 3);
        assert!(FONT_PATHS[0].contains("noto-sans/NotoSans"));
        assert!(FONT_PATHS[1].contains("noto-sans-symbols-2"));
        assert!(FONT_PATHS[2].contains("noto-sans-math"));
    }
