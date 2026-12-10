// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Decodifica animazioni raster in frame RGBA completi.
//! #UnFotogrammaAllaVolta: memoria e numero di frame restano sotto controllo.

use std::{io::Cursor, num::NonZeroU32, time::Duration};

use image::{AnimationDecoder, Frame, ImageDecoder};

use crate::{DecodeError, DecodeLimits};

/// Limite difensivo per le animazioni destinate alla UI.
pub const MAX_ANIMATION_FRAMES: usize = 120;

/// Formati animati supportati dal decoder.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AnimationFormat {
    /// Animated PNG (APNG).
    Png,
    /// WebP, inclusa la variante animata.
    WebP,
    /// GIF animata con trasparenza e temporizzazione per frame.
    Gif,
}

/// Un frame già composto sul canvas, pronto per il renderer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecodedFrame {
    width: u32,
    height: u32,
    pixels: Vec<u8>,
    delay: Duration,
}

impl DecodedFrame {
    pub const fn width(&self) -> u32 {
        self.width
    }

    pub const fn height(&self) -> u32 {
        self.height
    }

    pub fn pixels(&self) -> &[u8] {
        &self.pixels
    }

    pub const fn delay(&self) -> Duration {
        self.delay
    }
}

/// Sequenza RGBA con temporizzazione e numero di ripetizioni dichiarato.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecodedAnimation {
    frames: Vec<DecodedFrame>,
    /// None indica ripetizione infinita; Some(n) indica n riproduzioni totali.
    total_plays: Option<NonZeroU32>,
}

impl DecodedAnimation {
    pub fn frames(&self) -> &[DecodedFrame] {
        &self.frames
    }

    pub const fn total_plays(&self) -> Option<NonZeroU32> {
        self.total_plays
    }

    pub fn frame_count(&self) -> usize {
        self.frames.len()
    }
}

/// Decodifica un'animazione fuori dal thread grafico e applica limiti aggregati.
///
/// Ogni frame restituito dal backend è già composto con offset e disposal.
/// Il budget di output copre l'intera sequenza, non il singolo frame.
pub fn decode_animation(
    format: AnimationFormat,
    input: &[u8],
    limits: DecodeLimits,
) -> Result<DecodedAnimation, DecodeError> {
    if input.is_empty() {
        return Err(DecodeError::EmptyInput);
    }
    if input.len() > limits.max_input_bytes() {
        return Err(DecodeError::InputTooLarge);
    }

    match format {
        AnimationFormat::Png => decode_apng(input, limits),
        AnimationFormat::WebP => {
            let mut decoder = image::codecs::webp::WebPDecoder::new(Cursor::new(input))
                .map_err(map_image_error)?;
            if !decoder.has_animation() {
                return Err(DecodeError::UnsupportedFormat);
            }
            decoder
                .set_limits(backend_limits(limits))
                .map_err(map_image_error)?;
            collect_frames(decoder, limits)
        }
        AnimationFormat::Gif => {
            let mut decoder =
                image::codecs::gif::GifDecoder::new(Cursor::new(input)).map_err(map_image_error)?;
            decoder
                .set_limits(backend_limits(limits))
                .map_err(map_image_error)?;
            collect_frames(decoder, limits)
        }
    }
}

fn decode_apng(input: &[u8], limits: DecodeLimits) -> Result<DecodedAnimation, DecodeError> {
    let decoder =
        image::codecs::png::PngDecoder::with_limits(Cursor::new(input), backend_limits(limits))
            .map_err(map_image_error)?;

    if !decoder.is_apng().map_err(map_image_error)? {
        return Err(DecodeError::UnsupportedFormat);
    }

    let decoder = decoder.apng().map_err(map_image_error)?;
    collect_frames(decoder, limits)
}

fn collect_frames<'a, D>(decoder: D, limits: DecodeLimits) -> Result<DecodedAnimation, DecodeError>
where
    D: AnimationDecoder<'a>,
{
    // image 0.25.9 does not expose animation loop metadata on AnimationDecoder.
    // Use the format-independent safe default (one complete playback) rather than
    // inventing infinite playback. Loop metadata can be restored when the pinned
    // codec API exposes it without raising AureaOS' Rust 1.85 MSRV.
    let total_plays = Some(NonZeroU32::MIN);

    let mut frames = Vec::new();
    let mut total_bytes = 0usize;
    let mut iterator = decoder.into_frames();

    while let Some(frame) = iterator.next() {
        if frames.len() == MAX_ANIMATION_FRAMES {
            return Err(DecodeError::FrameLimitExceeded);
        }

        let frame = frame.map_err(map_image_error)?;
        let decoded = convert_frame(frame, limits)?;
        total_bytes = total_bytes
            .checked_add(decoded.pixels.len())
            .ok_or(DecodeError::OutputLimitExceeded)?;
        if total_bytes > limits.max_output_bytes() {
            return Err(DecodeError::OutputLimitExceeded);
        }
        frames.push(decoded);
    }

    if frames.is_empty() {
        return Err(DecodeError::InvalidImage);
    }

    Ok(DecodedAnimation {
        frames,
        total_plays,
    })
}

fn convert_frame(frame: Frame, limits: DecodeLimits) -> Result<DecodedFrame, DecodeError> {
    let delay = frame.delay();
    let (numerator, denominator) = delay.numer_denom_ms();
    let denominator = denominator.max(1);
    let millis = u64::from(numerator)
        .checked_add(u64::from(denominator) - 1)
        .ok_or(DecodeError::InvalidImage)?
        / u64::from(denominator);

    let image = frame.into_buffer();
    let width = image.width();
    let height = image.height();
    validate_dimensions(width, height, limits)?;
    let pixels = image.into_raw();
    let expected = expected_output_len(width, height)?;
    if pixels.len() != expected {
        return Err(DecodeError::InvalidDimensions);
    }

    Ok(DecodedFrame {
        width,
        height,
        pixels,
        // Timeline normalizza comunque i ritardi troppo brevi a 10 ms.
        delay: Duration::from_millis(millis),
    })
}

fn validate_dimensions(width: u32, height: u32, limits: DecodeLimits) -> Result<(), DecodeError> {
    if width == 0
        || height == 0
        || width > limits.max_dimension()
        || height > limits.max_dimension()
    {
        return Err(DecodeError::InvalidDimensions);
    }

    let pixels = u64::from(width)
        .checked_mul(u64::from(height))
        .ok_or(DecodeError::InvalidDimensions)?;
    if pixels > limits.max_pixels() {
        return Err(DecodeError::PixelLimitExceeded);
    }

    let bytes = pixels
        .checked_mul(4)
        .ok_or(DecodeError::InvalidDimensions)?;
    if bytes > limits.max_output_bytes() as u64 {
        return Err(DecodeError::OutputLimitExceeded);
    }
    Ok(())
}

fn expected_output_len(width: u32, height: u32) -> Result<usize, DecodeError> {
    let bytes = u64::from(width)
        .checked_mul(u64::from(height))
        .and_then(|pixels| pixels.checked_mul(4))
        .ok_or(DecodeError::InvalidDimensions)?;
    usize::try_from(bytes).map_err(|_| DecodeError::InvalidDimensions)
}

fn backend_limits(limits: DecodeLimits) -> image::Limits {
    let mut backend = image::Limits::default();
    backend.max_image_width = Some(limits.max_dimension());
    backend.max_image_height = Some(limits.max_dimension());
    backend.max_alloc = Some(limits.max_output_bytes() as u64);
    backend
}

fn map_image_error(error: image::ImageError) -> DecodeError {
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
