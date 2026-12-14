// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Independent three-zone geometry for the Dock.
//!
//! The left and right reservations are immutable anchors. The running-app
//! content receives only the remaining center viewport and scrolls inside it.

/// Output-local logical rectangle shared by Dock layout and hit testing.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DockZoneRect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl DockZoneRect {
    pub fn contains(self, point: (f32, f32)) -> bool {
        point.0 >= self.x
            && point.1 >= self.y
            && point.0 < self.x + self.width
            && point.1 < self.y + self.height
    }
}

/// Geometry for the fixed left/right Dock anchors and the scrollable center.
///
/// The center viewport is the only zone whose content may move. Its content
/// rectangle is expressed in output coordinates after applying scroll offset;
/// clipping must always be performed against center_viewport.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DockZoneGeometry {
    left: DockZoneRect,
    center_viewport: DockZoneRect,
    center_content: DockZoneRect,
    right: DockZoneRect,
    center_scroll_offset: f32,
    center_max_scroll: f32,
}

impl DockZoneGeometry {
    /// Reserves fixed side zones first, then allocates the remaining width to
    /// running applications. Excess center content is horizontally scrollable.
    ///
    /// left_width includes the A mark and all pinned Quick Launch slots.
    /// right_width includes essential controls, clock and the reserved
    /// additional-services/overflow area. The caller owns those policies.
    pub fn for_output(
        output_width: f32,
        surface_y: f32,
        surface_height: f32,
        left_width: f32,
        right_width: f32,
        center_content_width: f32,
        requested_scroll_offset: f32,
    ) -> Option<Self> {
        let values = [
            output_width,
            surface_y,
            surface_height,
            left_width,
            right_width,
            center_content_width,
            requested_scroll_offset,
        ];
        if values.iter().any(|value| !value.is_finite())
            || output_width <= 0.0
            || surface_y < 0.0
            || surface_height <= 0.0
            || left_width <= 0.0
            || right_width <= 0.0
            || center_content_width < 0.0
            || requested_scroll_offset < 0.0
            || left_width + right_width >= output_width
        {
            return None;
        }

        let center_width = output_width - left_width - right_width;
        let max_scroll = (center_content_width - center_width).max(0.0);
        let scroll = requested_scroll_offset.min(max_scroll);

        Some(Self {
            left: DockZoneRect {
                x: 0.0,
                y: surface_y,
                width: left_width,
                height: surface_height,
            },
            center_viewport: DockZoneRect {
                x: left_width,
                y: surface_y,
                width: center_width,
                height: surface_height,
            },
            center_content: DockZoneRect {
                x: left_width - scroll,
                y: surface_y,
                width: center_content_width.max(center_width),
                height: surface_height,
            },
            right: DockZoneRect {
                x: output_width - right_width,
                y: surface_y,
                width: right_width,
                height: surface_height,
            },
            center_scroll_offset: scroll,
            center_max_scroll: max_scroll,
        })
    }

    pub const fn left(self) -> DockZoneRect {
        self.left
    }

    pub const fn center_viewport(self) -> DockZoneRect {
        self.center_viewport
    }

    pub const fn center_content(self) -> DockZoneRect {
        self.center_content
    }

    pub const fn right(self) -> DockZoneRect {
        self.right
    }

    pub const fn center_scroll_offset(self) -> f32 {
        self.center_scroll_offset
    }

    pub const fn center_max_scroll(self) -> f32 {
        self.center_max_scroll
    }

    /// Returns new geometry with a relative center scroll delta.
    /// Fixed side-zone geometry remains identical.
    pub fn scroll_center(self, delta: f32) -> Option<Self> {
        if !delta.is_finite() {
            return None;
        }
        Self::for_output(
            self.left.width + self.center_viewport.width + self.right.width,
            self.left.y,
            self.left.height,
            self.left.width,
            self.right.width,
            self.center_content.width,
            (self.center_scroll_offset + delta).clamp(0.0, self.center_max_scroll),
        )
    }

    /// Tests center input only inside its clipped viewport.
    pub fn center_contains(self, point: (f32, f32)) -> bool {
        self.center_viewport.contains(point) && self.center_content.contains(point)
    }
}

#[cfg(test)]
mod tests {
    use super::DockZoneGeometry;

    fn geometry(content_width: f32, scroll: f32) -> DockZoneGeometry {
        DockZoneGeometry::for_output(1920.0, 1000.0, 68.0, 300.0, 360.0, content_width, scroll)
            .unwrap()
    }

    #[test]
    fn center_content_never_changes_fixed_side_zone_geometry() {
        let short = geometry(800.0, 0.0);
        let long = geometry(2400.0, 0.0);
        assert_eq!(short.left(), long.left());
        assert_eq!(short.right(), long.right());
        assert_eq!(short.center_viewport(), long.center_viewport());
    }

    #[test]
    fn center_scroll_moves_only_center_content() {
        let initial = geometry(2400.0, 0.0);
        let scrolled = initial.scroll_center(240.0).unwrap();
        assert_eq!(initial.left(), scrolled.left());
        assert_eq!(initial.right(), scrolled.right());
        assert_eq!(initial.center_viewport(), scrolled.center_viewport());
        assert_eq!(scrolled.center_scroll_offset(), 240.0);
        assert_eq!(scrolled.center_content().x, 60.0);
    }

    #[test]
    fn center_scroll_is_clamped_to_content_extent() {
        let initial = geometry(2400.0, 0.0);
        let end = initial.scroll_center(f32::MAX).unwrap();
        assert_eq!(end.center_scroll_offset(), end.center_max_scroll());
        let start = end.scroll_center(-f32::MAX).unwrap();
        assert_eq!(start.center_scroll_offset(), 0.0);
    }

    #[test]
    fn center_hit_testing_is_clipped_to_its_own_viewport() {
        let dock = geometry(2400.0, 0.0);
        assert!(dock.center_contains((310.0, 1020.0)));
        assert!(!dock.center_contains((299.0, 1020.0)));
        assert!(!dock.center_contains((1560.0, 1020.0)));
    }

    #[test]
    fn invalid_or_overlapping_reservations_are_rejected() {
        assert!(DockZoneGeometry::for_output(800.0, 0.0, 60.0, 400.0, 400.0, 0.0, 0.0).is_none());
        assert!(
            DockZoneGeometry::for_output(800.0, 0.0, 60.0, 300.0, 200.0, 900.0, f32::NAN).is_none()
        );
    }
}
