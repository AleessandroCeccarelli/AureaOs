// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! AureaOS-owned semantics for client-provided Wayland buffer orientation.
//!
//! This is deliberately separate from `OutputTransform`: a buffer transform
//! describes how a client arranged its pixels, not how a physical monitor is
//! mounted. Protocol adapters translate wire values into this type.

/// One of the eight orthogonal Wayland buffer orientations.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum BufferTransform {
    /// Buffer pixels are in their natural orientation.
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

impl BufferTransform {
    /// Whether the transformed buffer exchanges its width and height.
    pub const fn swaps_dimensions(self) -> bool {
        matches!(self, Self::Rotate90 | Self::Rotate270 | Self::Flipped90 | Self::Flipped270)
    }

    /// Maps normalized surface coordinates to inverse buffer texture coordinates.
    pub fn buffer_uv(self, u: f32, v: f32) -> Option<(f32, f32)> {
        if !u.is_finite() || !v.is_finite() {
            return None;
        }
        Some(match self {
            Self::Normal => (u, v),
            Self::Rotate90 => (v, 1.0 - u),
            Self::Rotate180 => (1.0 - u, 1.0 - v),
            Self::Rotate270 => (1.0 - v, u),
            Self::Flipped => (1.0 - u, v),
            Self::Flipped90 => (v, u),
            Self::Flipped180 => (u, 1.0 - v),
            Self::Flipped270 => (1.0 - v, 1.0 - u),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::BufferTransform;

    #[test]
    fn only_quarter_turns_swap_buffer_dimensions() {
        for transform in [BufferTransform::Rotate90, BufferTransform::Rotate270, BufferTransform::Flipped90, BufferTransform::Flipped270] {
            assert!(transform.swaps_dimensions(), "{transform:?}");
        }
        for transform in [BufferTransform::Normal, BufferTransform::Rotate180, BufferTransform::Flipped, BufferTransform::Flipped180] {
            assert!(!transform.swaps_dimensions(), "{transform:?}");
        }
    }

    #[test]
    fn all_eight_buffer_orientations_have_explicit_inverse_uv_mappings() {
        let cases = [
            (BufferTransform::Normal, (0.2, 0.3)),
            (BufferTransform::Rotate90, (0.3, 0.8)),
            (BufferTransform::Rotate180, (0.8, 0.7)),
            (BufferTransform::Rotate270, (0.7, 0.2)),
            (BufferTransform::Flipped, (0.8, 0.3)),
            (BufferTransform::Flipped90, (0.3, 0.2)),
            (BufferTransform::Flipped180, (0.2, 0.7)),
            (BufferTransform::Flipped270, (0.7, 0.8)),
        ];
        for (transform, expected) in cases {
            let actual = transform.buffer_uv(0.2, 0.3).unwrap();
            assert!((actual.0 - expected.0).abs() < f32::EPSILON);
            assert!((actual.1 - expected.1).abs() < f32::EPSILON);
        }
    }

    #[test]
    fn buffer_mapping_rejects_non_finite_coordinates() {
        assert!(BufferTransform::Normal.buffer_uv(f32::NAN, 0.5).is_none());
        assert!(BufferTransform::Normal.buffer_uv(0.5, f32::INFINITY).is_none());
    }
}
