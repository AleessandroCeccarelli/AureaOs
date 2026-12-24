// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! AureaOS-owned physical output orientation semantics.
//!
//! This type deliberately contains no Wayland or Smithay protocol types.
//! Protocol adapters must translate their native values at the boundary.

/// One of the eight orthogonal physical output orientations.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum OutputTransform {
    /// No rotation or reflection.
    #[default]
    Normal,
    /// Rotate clockwise by 90 degrees.
    Rotate90,
    /// Rotate by 180 degrees.
    Rotate180,
    /// Rotate clockwise by 270 degrees.
    Rotate270,
    /// Reflect across the vertical axis.
    Flipped,
    /// Reflect, then rotate clockwise by 90 degrees.
    Flipped90,
    /// Reflect, then rotate clockwise by 180 degrees.
    Flipped180,
    /// Reflect, then rotate clockwise by 270 degrees.
    Flipped270,
}

impl OutputTransform {
    /// Whether this orientation exchanges the width and height axes.
    pub const fn swaps_dimensions(self) -> bool {
        matches!(
            self,
            Self::Rotate90 | Self::Rotate270 | Self::Flipped90 | Self::Flipped270
        )
    }

    /// Returns the input-space extent required before applying this orientation.
    ///
    /// Quarter turns exchange the axes; half turns and reflections preserve them.
    pub const fn source_dimensions<T: Copy>(self, width: T, height: T) -> (T, T) {
        if self.swaps_dimensions() {
            (height, width)
        } else {
            (width, height)
        }
    }

    /// Maps normalized coordinates through this orientation.
    ///
    /// Inputs are expected in the unit square. Values are not clamped so
    /// callers can preserve coordinates outside the visible output bounds.
    pub const fn map_unit(self, x: f64, y: f64) -> (f64, f64) {
        match self {
            Self::Normal => (x, y),
            Self::Rotate90 => (1.0 - y, x),
            Self::Rotate180 => (1.0 - x, 1.0 - y),
            Self::Rotate270 => (y, 1.0 - x),
            Self::Flipped => (1.0 - x, y),
            Self::Flipped90 => (y, x),
            Self::Flipped180 => (x, 1.0 - y),
            Self::Flipped270 => (1.0 - y, 1.0 - x),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::OutputTransform;

    #[test]
    fn all_eight_orientations_have_explicit_coordinate_mappings() {
        let cases = [
            (OutputTransform::Normal, (0.2, 0.3)),
            (OutputTransform::Rotate90, (0.7, 0.2)),
            (OutputTransform::Rotate180, (0.8, 0.7)),
            (OutputTransform::Rotate270, (0.3, 0.8)),
            (OutputTransform::Flipped, (0.8, 0.3)),
            (OutputTransform::Flipped90, (0.3, 0.2)),
            (OutputTransform::Flipped180, (0.2, 0.7)),
            (OutputTransform::Flipped270, (0.7, 0.8)),
        ];

        for (transform, expected) in cases {
            assert_eq!(transform.map_unit(0.2, 0.3), expected);
        }
    }

    #[test]
    fn only_quarter_turn_orientations_swap_dimensions() {
        for transform in [
            OutputTransform::Rotate90,
            OutputTransform::Rotate270,
            OutputTransform::Flipped90,
            OutputTransform::Flipped270,
        ] {
            assert!(transform.swaps_dimensions(), "{transform:?}");
        }

        for transform in [
            OutputTransform::Normal,
            OutputTransform::Rotate180,
            OutputTransform::Flipped,
            OutputTransform::Flipped180,
        ] {
            assert!(!transform.swaps_dimensions(), "{transform:?}");
        }
    }

    #[test]
    fn source_dimensions_exchange_axes_only_for_quarter_turns() {
        for transform in [
            OutputTransform::Rotate90,
            OutputTransform::Rotate270,
            OutputTransform::Flipped90,
            OutputTransform::Flipped270,
        ] {
            assert_eq!(transform.source_dimensions(1920, 1080), (1080, 1920));
        }

        for transform in [
            OutputTransform::Normal,
            OutputTransform::Rotate180,
            OutputTransform::Flipped,
            OutputTransform::Flipped180,
        ] {
            assert_eq!(transform.source_dimensions(1920, 1080), (1920, 1080));
        }
    }

    #[test]
    fn normal_is_the_default_orientation() {
        assert_eq!(OutputTransform::default(), OutputTransform::Normal);
    }
}
