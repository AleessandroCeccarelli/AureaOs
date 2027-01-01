// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

use std::{error::Error, fmt};

/// Failure while validating or copying a CPU-rendered frame into GBM memory.
#[derive(Debug)]
pub enum KmsFrameUploadError {
    InvalidSourceFrame,
    UnsupportedPixelFormat(gbm::Format),
    DimensionMismatch {
        source_width: u32,
        source_height: u32,
        destination_width: u32,
        destination_height: u32,
    },
    DestinationStrideTooSmall {
        stride: usize,
        minimum: usize,
    },
    MappingFailed(String),
}

impl fmt::Display for KmsFrameUploadError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSourceFrame => {
                formatter.write_str("CPU frame has invalid dimensions, stride, or pixel storage")
            }
            Self::UnsupportedPixelFormat(format) => write!(
                formatter,
                "GBM format {format:?} is not a supported 32-bit RGB scanout format"
            ),
            Self::DimensionMismatch {
                source_width,
                source_height,
                destination_width,
                destination_height,
            } => write!(
                formatter,
                "CPU frame is {source_width}x{source_height}, destination is {destination_width}x{destination_height}"
            ),
            Self::DestinationStrideTooSmall { stride, minimum } => write!(
                formatter,
                "GBM destination stride {stride} is smaller than required {minimum}"
            ),
            Self::MappingFailed(message) => {
                write!(formatter, "GBM framebuffer mapping failed: {message}")
            }
        }
    }
}

impl Error for KmsFrameUploadError {}
