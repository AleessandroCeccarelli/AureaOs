// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

use gbm::Format;

use crate::memory::{KmsFrameUploadError, KmsOwnedGbmScanoutFramebuffer};

use super::KmsCpuFrame;

/// Copies renderer output into an allocated GBM framebuffer.
#[derive(Debug, Default, Clone, Copy)]
pub struct KmsFrameUploadManager;

impl KmsFrameUploadManager {
    /// Uploads BGRA8888 bytes to a buffer that has not been submitted to KMS.
    /// The caller owns synchronization and must never mutate a current scanout.
    pub fn upload_bgra8888(
        &self,
        framebuffer: &mut KmsOwnedGbmScanoutFramebuffer,
        frame: KmsCpuFrame<'_>,
    ) -> Result<(), KmsFrameUploadError> {
        let allocation = framebuffer.allocation();
        let format = allocation.format();
        if !matches!(format, Format::Argb8888 | Format::Xrgb8888) {
            return Err(KmsFrameUploadError::UnsupportedPixelFormat(format));
        }
        if frame.width() != allocation.width() || frame.height() != allocation.height() {
            return Err(KmsFrameUploadError::DimensionMismatch {
                source_width: frame.width(),
                source_height: frame.height(),
                destination_width: allocation.width(),
                destination_height: allocation.height(),
            });
        }

        let row_bytes = (frame.width() as usize)
            .checked_mul(4)
            .ok_or(KmsFrameUploadError::InvalidSourceFrame)?;
        framebuffer
            .backing_mut()
            .map_mut(0, 0, frame.width(), frame.height(), |mut mapped| {
                let destination_stride = mapped.stride() as usize;
                if destination_stride < row_bytes {
                    return Err(KmsFrameUploadError::DestinationStrideTooSmall {
                        stride: destination_stride,
                        minimum: row_bytes,
                    });
                }
                let destination = mapped.buffer_mut();
                for row in 0..frame.height() as usize {
                    let source_start = row * frame.stride();
                    let destination_start = row * destination_stride;
                    destination[destination_start..destination_start + row_bytes]
                        .copy_from_slice(&frame.pixels()[source_start..source_start + row_bytes]);
                }
                Ok(())
            })
            .map_err(|error| KmsFrameUploadError::MappingFailed(error.to_string()))?
    }
}
