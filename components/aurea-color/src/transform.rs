// SPDX-License-Identifier: GPL-3.0-or-later
// AureaOS — Color Management

//! Backend-independent contract for profile-to-profile pixel transforms.

use crate::{IccHeaderError, inspect_profile};

/// ICC rendering intent used when mapping colors between profile gamuts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RenderingIntent {
    Perceptual,
    RelativeColorimetric,
    Saturation,
    AbsoluteColorimetric,
}

/// Options that affect the ICC transform, not the source profile bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ColorTransformOptions {
    pub rendering_intent: RenderingIntent,
    pub black_point_compensation: bool,
}

impl Default for ColorTransformOptions {
    fn default() -> Self {
        Self {
            rendering_intent: RenderingIntent::RelativeColorimetric,
            black_point_compensation: true,
        }
    }
}

/// Errors raised before or during a profile-to-profile transform.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColorTransformError {
    InvalidSourceProfile(IccHeaderError),
    InvalidDestinationProfile(IccHeaderError),
    InvalidPixelBuffer,
    UnsupportedTransform,
    EngineFailure,
}

/// Executes color transforms using validated ICC profile data.
///
/// Pixels are interleaved RGBA float samples. Their transfer function is
/// defined by the caller's pipeline stage; the engine must not silently
/// assume one. Values outside 0..=1 are permitted for extended-range/HDR
/// workflows. Alpha must remain unchanged.
pub trait ColorTransformEngine: Send + Sync {
    /// Transforms pixel_count RGBA pixels in place.
    ///
    /// The slice must contain exactly pixel_count * 4 finite components.
    fn transform_rgba_f32(
        &self,
        source_profile: &[u8],
        destination_profile: &[u8],
        pixels: &mut [f32],
        pixel_count: usize,
        options: ColorTransformOptions,
    ) -> Result<(), ColorTransformError>;
}

/// Validates profile payloads and the pixel buffer before calling an engine.
pub fn transform_rgba_f32(
    engine: &dyn ColorTransformEngine,
    source_profile: &[u8],
    destination_profile: &[u8],
    pixels: &mut [f32],
    pixel_count: usize,
    options: ColorTransformOptions,
) -> Result<(), ColorTransformError> {
    inspect_profile(source_profile).map_err(ColorTransformError::InvalidSourceProfile)?;
    inspect_profile(destination_profile).map_err(ColorTransformError::InvalidDestinationProfile)?;

    let expected_components = pixel_count
        .checked_mul(4)
        .ok_or(ColorTransformError::InvalidPixelBuffer)?;
    if pixels.len() != expected_components || pixels.iter().any(|value| !value.is_finite()) {
        return Err(ColorTransformError::InvalidPixelBuffer);
    }

    engine.transform_rgba_f32(
        source_profile,
        destination_profile,
        pixels,
        pixel_count,
        options,
    )
}

