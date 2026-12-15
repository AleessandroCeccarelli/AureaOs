// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-Platform/aurea-compositor/src/drm/smithay_output/artwork.rs.
use super::selection_outline_snapshot;

    #[test]
    fn selection_outline_has_transparent_center_and_premultiplied_border() {
        let snapshot = selection_outline_snapshot().unwrap();
        assert_eq!((snapshot.width(), snapshot.height()), (64, 64));

        let border = &snapshot.pixels()[0..4];
        assert_eq!(border, [0, 68, 120, 144]);

        let center_offset = (32 * 64 + 32) * 4;
        assert_eq!(
            &snapshot.pixels()[center_offset..center_offset + 4],
            [0, 0, 0, 0]
        );

        assert!(
            snapshot
                .pixels()
                .as_chunks::<4>()
                .0
                .iter()
                .all(|pixel| pixel[0] <= pixel[3] && pixel[1] <= pixel[3] && pixel[2] <= pixel[3])
        );
    }
