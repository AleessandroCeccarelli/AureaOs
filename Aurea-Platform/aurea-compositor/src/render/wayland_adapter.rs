// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Narrow adapters from Wayland backend values into AureaOS render semantics.

use smithay::utils::Transform;

use super::buffer_transform::BufferTransform;

/// Converts a committed Wayland buffer transform into AureaOS geometry semantics.
///
/// Keep this conversion at the protocol/backend edge. Rendering and desktop
/// policy must consume `BufferTransform`, never Smithay's utility type.
pub(crate) const fn buffer_transform_from_smithay(transform: Transform) -> BufferTransform {
    match transform {
        Transform::Normal => BufferTransform::Normal,
        Transform::_90 => BufferTransform::Rotate90,
        Transform::_180 => BufferTransform::Rotate180,
        Transform::_270 => BufferTransform::Rotate270,
        Transform::Flipped => BufferTransform::Flipped,
        Transform::Flipped90 => BufferTransform::Flipped90,
        Transform::Flipped180 => BufferTransform::Flipped180,
        Transform::Flipped270 => BufferTransform::Flipped270,
    }
}

#[cfg(test)]
mod tests {
    use super::{buffer_transform_from_smithay, BufferTransform};
    use smithay::utils::Transform;

    #[test]
    fn all_wayland_backend_orientations_map_to_native_buffer_semantics() {
        let cases = [
            (Transform::Normal, BufferTransform::Normal),
            (Transform::_90, BufferTransform::Rotate90),
            (Transform::_180, BufferTransform::Rotate180),
            (Transform::_270, BufferTransform::Rotate270),
            (Transform::Flipped, BufferTransform::Flipped),
            (Transform::Flipped90, BufferTransform::Flipped90),
            (Transform::Flipped180, BufferTransform::Flipped180),
            (Transform::Flipped270, BufferTransform::Flipped270),
        ];

        for (backend, native) in cases {
            assert_eq!(buffer_transform_from_smithay(backend), native);
        }
    }
}
