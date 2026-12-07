// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Capture Core
// Copyright (C) 2026 Alessandro Ceccarelli

//! Owned video-frame data shared by capture backends and media encoders.

use crate::CaptureFrameError;

/// Pixel byte order produced by a capture backend.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CapturePixelFormat {
    Rgba8,
    Bgra8,
}

impl CapturePixelFormat {
    pub const fn bytes_per_pixel(self) -> usize {
        4
    }
}

/// Monotonic presentation timestamp in nanoseconds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct CaptureTimestamp(u64);

impl CaptureTimestamp {
    pub const fn from_nanos(value: u64) -> Self {
        Self(value)
    }

    pub const fn as_nanos(self) -> u64 {
        self.0
    }
}

/// An owned, tightly packed frame ready for image or video processing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CaptureFrame {
    width: u32,
    height: u32,
    stride: usize,
    format: CapturePixelFormat,
    timestamp: CaptureTimestamp,
    pixels: Vec<u8>,
}

impl CaptureFrame {
    /// Creates a frame after validating dimensions, stride and byte length.
    pub fn new(
        width: u32,
        height: u32,
        stride: usize,
        format: CapturePixelFormat,
        timestamp: CaptureTimestamp,
        pixels: Vec<u8>,
    ) -> Result<Self, CaptureFrameError> {
        if width == 0 || height == 0 {
            return Err(CaptureFrameError::InvalidDimensions);
        }

        let minimum_stride = (width as usize)
            .checked_mul(format.bytes_per_pixel())
            .ok_or(CaptureFrameError::SizeOverflow)?;
        if stride < minimum_stride {
            return Err(CaptureFrameError::InvalidStride);
        }

        let expected_len = stride
            .checked_mul(height as usize)
            .ok_or(CaptureFrameError::SizeOverflow)?;
        if pixels.len() != expected_len {
            return Err(CaptureFrameError::InvalidBufferLength);
        }

        Ok(Self {
            width,
            height,
            stride,
            format,
            timestamp,
            pixels,
        })
    }

    pub const fn width(&self) -> u32 {
        self.width
    }

    pub const fn height(&self) -> u32 {
        self.height
    }

    pub const fn stride(&self) -> usize {
        self.stride
    }

    pub const fn format(&self) -> CapturePixelFormat {
        self.format
    }

    pub const fn timestamp(&self) -> CaptureTimestamp {
        self.timestamp
    }

    pub fn pixels(&self) -> &[u8] {
        &self.pixels
    }

    pub fn byte_len(&self) -> usize {
        self.pixels.len()
    }
}


#[cfg(test)]
mod tests {
    use super::{CaptureFrame, CapturePixelFormat, CaptureTimestamp};
    use crate::CaptureFrameError;

    #[test]
    fn constructs_tightly_packed_rgba_and_bgra_frames() {
        for format in [CapturePixelFormat::Rgba8, CapturePixelFormat::Bgra8] {
            let frame = CaptureFrame::new(
                2,
                1,
                8,
                format,
                CaptureTimestamp::from_nanos(123),
                vec![1, 2, 3, 4, 5, 6, 7, 8],
            ).unwrap();

            assert_eq!(frame.width(), 2);
            assert_eq!(frame.height(), 1);
            assert_eq!(frame.stride(), 8);
            assert_eq!(frame.format(), format);
            assert_eq!(frame.timestamp().as_nanos(), 123);
            assert_eq!(frame.byte_len(), 8);
        }
    }

    #[test]
    fn rejects_zero_width_and_zero_height() {
        assert_eq!(
            CaptureFrame::new(0, 1, 4, CapturePixelFormat::Rgba8, CaptureTimestamp::from_nanos(1), vec![0; 4]),
            Err(CaptureFrameError::InvalidDimensions)
        );
        assert_eq!(
            CaptureFrame::new(1, 0, 4, CapturePixelFormat::Rgba8, CaptureTimestamp::from_nanos(1), vec![]),
            Err(CaptureFrameError::InvalidDimensions)
        );
    }

    #[test]
    fn rejects_stride_smaller_than_one_row_of_pixels() {
        assert_eq!(
            CaptureFrame::new(2, 1, 7, CapturePixelFormat::Rgba8, CaptureTimestamp::from_nanos(1), vec![0; 7]),
            Err(CaptureFrameError::InvalidStride)
        );
    }

    #[test]
    fn rejects_buffers_that_do_not_match_stride_times_height() {
        assert_eq!(
            CaptureFrame::new(2, 2, 8, CapturePixelFormat::Rgba8, CaptureTimestamp::from_nanos(1), vec![0; 15]),
            Err(CaptureFrameError::InvalidBufferLength)
        );
        assert_eq!(
            CaptureFrame::new(2, 2, 12, CapturePixelFormat::Rgba8, CaptureTimestamp::from_nanos(1), vec![0; 16]),
            Err(CaptureFrameError::InvalidBufferLength)
        );
    }

    #[test]
    fn accepts_explicit_row_padding_when_buffer_length_matches() {
        let frame = CaptureFrame::new(
            1,
            2,
            8,
            CapturePixelFormat::Rgba8,
            CaptureTimestamp::from_nanos(2),
            vec![0; 16],
        ).unwrap();

        assert_eq!(frame.stride(), 8);
        assert_eq!(frame.byte_len(), 16);
    }

    #[test]
    fn rejects_dimension_and_buffer_size_arithmetic_overflow() {
        assert_eq!(
            CaptureFrame::new(
                u32::MAX,
                u32::MAX,
                usize::MAX,
                CapturePixelFormat::Rgba8,
                CaptureTimestamp::from_nanos(3),
                Vec::new(),
            ),
            Err(CaptureFrameError::SizeOverflow)
        );
    }
}
