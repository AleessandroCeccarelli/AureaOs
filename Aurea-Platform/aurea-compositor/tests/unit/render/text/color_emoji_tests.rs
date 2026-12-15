// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-Platform/aurea-compositor/src/render/text/color_emoji.rs.
use super::effective_pixel_size;

    #[test]
    fn fractional_emoji_size_uses_the_same_integer_strike_and_advance_scale() {
        assert_eq!(effective_pixel_size(16.1).unwrap(), (17, 17.0));
        assert_eq!(effective_pixel_size(16.0).unwrap(), (16, 16.0));
    }

    #[test]
    fn emoji_size_rejects_non_finite_and_out_of_range_values() {
        for size in [f32::NAN, f32::INFINITY, 0.0, 0.99, 256.01] {
            assert!(effective_pixel_size(size).is_err(), "{size}");
        }
    }

    #[test]
    fn maximum_emoji_size_is_supported() {
        assert_eq!(effective_pixel_size(256.0).unwrap(), (256, 256.0));
    }
