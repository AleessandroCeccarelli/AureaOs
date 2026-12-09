// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

#[cfg(feature = "heif")]
use crate::heif;
use crate::{DecodeError, DecodeLimits, jpeg, raster};

/// Encoded still-image format accepted by the media service.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImageFormat {
    Jpeg,
    Png,
    Bmp,
    Tiff,
    WebP,
    Avif,
}

/// Pixel layout returned by the media service.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PixelFormat {
    Rgba8,
}

/// Owned, tightly packed decoded image pixels.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecodedImage {
    width: u32,
    height: u32,
    format: PixelFormat,
    pixels: Vec<u8>,
}

impl DecodedImage {
    fn new(width: u32, height: u32, pixels: Vec<u8>) -> Self {
        Self {
            width,
            height,
            format: PixelFormat::Rgba8,
            pixels,
        }
    }

    pub const fn width(&self) -> u32 {
        self.width
    }
    pub const fn height(&self) -> u32 {
        self.height
    }
    pub const fn format(&self) -> PixelFormat {
        self.format
    }
    pub fn pixels(&self) -> &[u8] {
        &self.pixels
    }
    pub fn byte_len(&self) -> usize {
        self.pixels.len()
    }
    pub fn into_pixels(self) -> Vec<u8> {
        self.pixels
    }
}

/// Decodes a still image synchronously under explicit limits.
///
/// Call from a bounded worker, never from a compositor/rendering thread.
pub fn decode(
    format: ImageFormat,
    input: &[u8],
    limits: DecodeLimits,
) -> Result<DecodedImage, DecodeError> {
    if input.is_empty() {
        return Err(DecodeError::EmptyInput);
    }
    if input.len() > limits.max_input_bytes() {
        return Err(DecodeError::InputTooLarge);
    }

    let decoded = match format {
        ImageFormat::Jpeg => jpeg::decode(input, limits),
        ImageFormat::Png | ImageFormat::Bmp | ImageFormat::Tiff | ImageFormat::WebP => {
            raster::decode(format, input, limits)
        }
        ImageFormat::Avif => {
            #[cfg(feature = "heif")]
            {
                heif::decode(format, input, limits)
            }
            #[cfg(not(feature = "heif"))]
            {
                let _ = (input, limits);
                Err(DecodeError::UnsupportedFormat)
            }
        }
    }?;
    Ok(DecodedImage::new(decoded.0, decoded.1, decoded.2))
}

/// Decodes a static sticker, preserving its transparent RGBA pixels.
///
/// Only PNG and WebP are accepted. Animated PNG and animated WebP are
/// rejected instead of silently importing their first frame; callers that
/// want motion must use the bounded animation decoder and worker.
pub fn decode_sticker(
    format: ImageFormat,
    input: &[u8],
    limits: DecodeLimits,
) -> Result<DecodedImage, DecodeError> {
    if input.is_empty() {
        return Err(DecodeError::EmptyInput);
    }
    if input.len() > limits.max_input_bytes() {
        return Err(DecodeError::InputTooLarge);
    }

    use std::io::Cursor;
    use image::ImageDecoder;

    match format {
        ImageFormat::Png => {
            let decoder = image::codecs::png::PngDecoder::new(Cursor::new(input))
                .map_err(map_sticker_backend_error)?;
            if decoder.is_apng().map_err(map_sticker_backend_error)? {
                return Err(DecodeError::UnsupportedFormat);
            }
        }
        ImageFormat::WebP => {
            let decoder = image::codecs::webp::WebPDecoder::new(Cursor::new(input))
                .map_err(map_sticker_backend_error)?;
            if decoder.has_animation() {
                return Err(DecodeError::UnsupportedFormat);
            }
        }
        _ => return Err(DecodeError::UnsupportedFormat),
    }

    decode(format, input, limits)
}

fn map_sticker_backend_error(error: image::ImageError) -> DecodeError {
    match error {
        image::ImageError::Limits(limit) => match limit.kind() {
            image::error::LimitErrorKind::DimensionError => DecodeError::InvalidDimensions,
            image::error::LimitErrorKind::InsufficientMemory => DecodeError::OutputLimitExceeded,
            _ => DecodeError::DecoderFailure,
        },
        image::ImageError::Unsupported(_) => DecodeError::UnsupportedFormat,
        image::ImageError::Decoding(_) | image::ImageError::IoError(_) => DecodeError::InvalidImage,
        image::ImageError::Encoding(_) => DecodeError::DecoderFailure,
        image::ImageError::Parameter(_) => DecodeError::InvalidImage,
    }
}

#[cfg(test)]
#[path = "tests/decoder.rs"]
mod tests;
