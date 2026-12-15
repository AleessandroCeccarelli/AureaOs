// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-Platform/aurea-compositor/src/compositor/snap_assist.rs.
use super::{candidate_card_contains, contains};
    use crate::tiling::TileRect;

    #[test]
    fn candidate_card_hit_regions_leave_the_underlying_window_area_available() {
        let bounds = TileRect::new(400, 200, 800, 600).unwrap();

        assert!(candidate_card_contains(bounds, 420, 220));
        assert!(candidate_card_contains(bounds, 420, 250));
        assert!(!candidate_card_contains(bounds, 700, 400));
        assert!(!candidate_card_contains(bounds, 1200, 900));
    }

    #[test]
    fn thumbnail_hit_region_is_clipped_to_small_candidate_bounds() {
        let bounds = TileRect::new(10, 20, 100, 50).unwrap();

        assert!(candidate_card_contains(bounds, 50, 25));
        assert!(candidate_card_contains(bounds, 50, 55));
        assert!(!candidate_card_contains(bounds, 111, 55));
        assert!(!contains(bounds, 111, 55));
    }
