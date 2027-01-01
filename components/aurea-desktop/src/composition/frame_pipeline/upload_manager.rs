// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop composition
// Copyright (C) 2026 Alessandro Ceccarelli

use aurea_compositor::renderer::{RenderedFrame, RenderedPixelFormat};
use aurea_display::DisplayPreparedKmsFramebuffer;
use aurea_kms::{KmsCpuFrame, KmsFrameUploadError};

/// Adapts the compositor's owned frame into the Display/KMS upload contract.
#[derive(Debug, Default, Clone, Copy)]
pub(crate) struct CompositorFrameUploadManager;

impl CompositorFrameUploadManager {
    /// Uploads one composed frame into a prepared back buffer.
    /// The caller must guarantee this framebuffer is not current scanout.
    pub(crate) fn upload(
        &self,
        destination: &mut DisplayPreparedKmsFramebuffer,
        rendered: &RenderedFrame,
    ) -> Result<(), KmsFrameUploadError> {
        match rendered.format() {
            RenderedPixelFormat::Bgra8888Premultiplied => {
                let source = KmsCpuFrame::new(
                    rendered.target().pixel_width(),
                    rendered.target().pixel_height(),
                    rendered.stride() as usize,
                    rendered.pixels(),
                )?;
                destination.upload_cpu_frame(source)
            }
        }
    }
}
