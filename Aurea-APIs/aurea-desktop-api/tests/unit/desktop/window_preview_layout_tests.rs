// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-APIs/aurea-desktop-api/src/desktop/window_preview_layout.rs.
use super::*;
    use crate::desktop::{DesktopPoint, DesktopRect};

    fn output() -> DesktopRect {
        DesktopRect::new(DesktopPoint::new(100, 50), 1_000, 700).unwrap()
    }

    #[test]
    fn grid_preserves_window_aspect_ratio_and_stays_inside_output() {
        let windows = [
            DesktopWindowPreviewInput {
                id: "wide".into(),
                width: 1600,
                height: 900,
            },
            DesktopWindowPreviewInput {
                id: "portrait".into(),
                width: 800,
                height: 1200,
            },
        ];
        let previews = DesktopWindowPreviewLayout::grid(output(), &windows, 2, 24, 16);
        assert_eq!(previews.len(), 2);
        for preview in previews {
            let bounds = preview.bounds();
            assert!(output().contains(bounds.origin()));
            assert!(bounds.origin().x as i64 + bounds.width() as i64 <= 1_100);
            assert!(bounds.origin().y as i64 + bounds.height() as i64 <= 750);
        }
        let wide = DesktopWindowPreviewLayout::grid(output(), &windows[..1], 1, 24, 16);
        let bounds = wide[0].bounds();
        assert!((bounds.width() as f64 / bounds.height() as f64 - 16.0 / 9.0).abs() < 0.01);
    }

    #[test]
    fn grid_uses_global_logical_output_origin() {
        let windows = [DesktopWindowPreviewInput {
            id: "one".into(),
            width: 800,
            height: 600,
        }];
        let previews = DesktopWindowPreviewLayout::grid(output(), &windows, 1, 20, 12);
        assert!(previews[0].bounds().origin().x >= 100);
        assert!(previews[0].bounds().origin().y >= 50);
    }

    #[test]
    fn invalid_windows_are_skipped_and_empty_layouts_are_safe() {
        let windows = [
            DesktopWindowPreviewInput {
                id: String::new(),
                width: 800,
                height: 600,
            },
            DesktopWindowPreviewInput {
                id: "invalid".into(),
                width: 0,
                height: 600,
            },
            DesktopWindowPreviewInput {
                id: "valid".into(),
                width: 800,
                height: 600,
            },
        ];
        let previews = DesktopWindowPreviewLayout::grid(output(), &windows, 2, 20, 12);
        assert_eq!(previews.len(), 1);
        assert!(DesktopWindowPreviewLayout::grid(output(), &windows, 0, 20, 12).is_empty());
        assert!(DesktopWindowPreviewLayout::grid(output(), &[], 2, 20, 12).is_empty());
    }

    #[test]
    fn preview_hit_testing_uses_global_bounds_and_excludes_far_edges() {
        let windows = [DesktopWindowPreviewInput {
            id: "window".into(),
            width: 800,
            height: 600,
        }];
        let previews = DesktopWindowPreviewLayout::grid(output(), &windows, 1, 20, 12);
        let preview = &previews[0];
        let bounds = preview.bounds();
        let origin = bounds.origin();

        assert_eq!(
            DesktopWindowPreviewLayout::preview_at(&previews, origin).map(DesktopWindowPreview::id),
            Some("window")
        );
        assert!(
            DesktopWindowPreviewLayout::preview_at(
                &previews,
                DesktopPoint::new(origin.x + i32::try_from(bounds.width()).unwrap(), origin.y)
            )
            .is_none()
        );
    }

    #[test]
    fn overlapping_preview_hit_testing_prefers_the_last_preview() {
        let bounds = DesktopRect::new(DesktopPoint::new(10, 10), 100, 80).unwrap();
        let previews = vec![
            DesktopWindowPreview {
                id: "back".into(),
                bounds,
            },
            DesktopWindowPreview {
                id: "front".into(),
                bounds,
            },
        ];

        assert_eq!(
            DesktopWindowPreviewLayout::preview_at(&previews, DesktopPoint::new(20, 20))
                .map(DesktopWindowPreview::id),
            Some("front")
        );
    }

    #[test]
    fn excessive_spacing_produces_no_out_of_bounds_rectangles() {
        let windows = [DesktopWindowPreviewInput {
            id: "one".into(),
            width: 800,
            height: 600,
        }];
        assert!(DesktopWindowPreviewLayout::grid(output(), &windows, 1, 600, 12).is_empty());
    }
