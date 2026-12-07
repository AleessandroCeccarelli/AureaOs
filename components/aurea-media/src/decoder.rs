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


#[cfg(test)]
mod tests {
    use super::{ImageFormat, PixelFormat, decode};
    use crate::{DecodeError, DecodeLimits};

    fn png_1x1() -> Vec<u8> {
        use image::{DynamicImage, ImageBuffer, Rgba};
        let image = DynamicImage::ImageRgba8(ImageBuffer::from_pixel(
            1,
            1,
            Rgba([12, 34, 56, 255]),
        ));
        let mut encoded = std::io::Cursor::new(Vec::new());
        image.write_to(&mut encoded, image::ImageFormat::Png).unwrap();
        encoded.into_inner()
    }

    #[test]
    fn rejects_empty_input_before_decoder_dispatch() {
        assert_eq!(
            decode(ImageFormat::Png, &[], DecodeLimits::default()),
            Err(DecodeError::EmptyInput)
        );
    }

    #[test]
    fn rejects_compressed_input_over_the_configured_limit() {
        let limits = DecodeLimits::new(4, 16, 256, 1024);
        assert_eq!(
            decode(ImageFormat::Png, &[1, 2, 3, 4, 5], limits),
            Err(DecodeError::InputTooLarge)
        );
    }

    #[test]
    fn decodes_png_to_owned_tightly_packed_rgba_pixels() {
        let image = decode(ImageFormat::Png, &png_1x1(), DecodeLimits::default()).unwrap();

        assert_eq!(image.width(), 1);
        assert_eq!(image.height(), 1);
        assert_eq!(image.format(), PixelFormat::Rgba8);
        assert_eq!(image.byte_len(), 4);
        assert_eq!(image.pixels(), &[12, 34, 56, 255]);
        assert_eq!(image.clone().into_pixels(), image.pixels());
    }

    #[test]
    fn enforces_decoded_pixel_count_limit() {
        let limits = DecodeLimits::new(4096, 16, 0, 4096);
        assert_eq!(
            decode(ImageFormat::Png, &png_1x1(), limits),
            Err(DecodeError::PixelLimitExceeded)
        );
    }

    #[test]
    fn enforces_decoded_output_memory_limit() {
        let limits = DecodeLimits::new(4096, 16, 16, 3);
        assert_eq!(
            decode(ImageFormat::Png, &png_1x1(), limits),
            Err(DecodeError::OutputLimitExceeded)
        );
    }

    #[test]
    fn rejects_dimensions_above_configured_maximum() {
        let limits = DecodeLimits::new(4096, 0, 16, 4096);
        assert_eq!(
            decode(ImageFormat::Png, &png_1x1(), limits),
            Err(DecodeError::InvalidDimensions)
        );
    }

    #[test]
    fn malformed_raster_payload_is_not_returned_as_an_image() {
        assert_eq!(
            decode(ImageFormat::Png, b"not a PNG", DecodeLimits::default()),
            Err(DecodeError::InvalidImage)
        );
    }

    #[cfg(not(feature = "heif"))]
    #[test]
    fn avif_is_explicitly_unsupported_when_heif_feature_is_disabled() {
        assert_eq!(
            decode(ImageFormat::Avif, &[0, 1, 2, 3], DecodeLimits::default()),
            Err(DecodeError::UnsupportedFormat)
        );
    }
}
