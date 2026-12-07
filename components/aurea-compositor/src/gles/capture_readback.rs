// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Capability-checked synchronous readback from a Smithay GLES target.

use aurea_desktop_api::application::{CaptureFrame, CapturePixelFormat, CaptureTimestamp};

use smithay::{
    backend::{
        allocator::Fourcc,
        renderer::{
            gles::GlesRenderer,
            ExportMem, TextureMapping, Bind,
        },
    },
    utils::{Buffer, Rectangle, Size},
};

use super::capture_target::{GlesCaptureTarget, CAPTURE_TARGET_FORMAT};

/// Owned RGBA8 pixels copied from a GLES capture renderbuffer.
///
/// Smithay reports GLES mappings as vertically flipped relative to the
/// compositor's top-left output coordinate system. `pixels` is normalized
/// to top-to-bottom row order before this value is returned.
#[derive(Debug)]
pub struct GlesCapturePixels {
    width: u32,
    height: u32,
    stride: usize,
    pixels: Vec<u8>,
}

impl GlesCapturePixels {
    pub const fn width(&self) -> u32 { self.width }
    pub const fn height(&self) -> u32 { self.height }
    pub const fn stride(&self) -> usize { self.stride }
    pub fn pixels(&self) -> &[u8] { &self.pixels }
    pub fn into_pixels(self) -> Vec<u8> { self.pixels }

    /// Converts the owned pixels into the technology-independent capture frame.
    pub fn into_capture_frame(
        self,
        timestamp: CaptureTimestamp,
    ) -> Result<CaptureFrame, String> {
        CaptureFrame::new(
            self.width,
            self.height,
            self.stride,
            CapturePixelFormat::Rgba8,
            timestamp,
            self.pixels,
        )
        .map_err(|error| format!("captured GLES frame validation failed: {error}"))
    }
}

/// Copies one completed offscreen target into owned, top-to-bottom RGBA8 bytes.
///
/// This uses Smithay's `ExportMem::copy_framebuffer` followed by `map_texture`.
/// The mapping operation may block for GPU completion and is therefore limited
/// to screenshot/correctness prototypes; do not call it on every recording frame.
pub fn readback_capture_target(
    renderer: &mut GlesRenderer,
    target: &mut GlesCaptureTarget,
) -> Result<GlesCapturePixels, String> {
    let spec = target.spec();
    let width = i32::try_from(spec.width())
        .map_err(|_| "capture readback width exceeds Smithay's signed range")?;
    let height = i32::try_from(spec.height())
        .map_err(|_| "capture readback height exceeds Smithay's signed range")?;
    let region = Rectangle::from_size(Size::<i32, Buffer>::from((width, height)));

    let framebuffer = renderer
        .bind(target.renderbuffer_mut())
        .map_err(|error| format!("Smithay capture readback bind failed: {error}"))?;
    let mapping = renderer
        .copy_framebuffer(&framebuffer, region, CAPTURE_TARGET_FORMAT)
        .map_err(|error| format!("Smithay capture framebuffer export failed: {error}"))?;

    if TextureMapping::format(&mapping) != Fourcc::Abgr8888 {
        return Err(format!(
            "Smithay capture readback returned unexpected pixel format {:?}",
            TextureMapping::format(&mapping)
        ));
    }

    // Smithay 0.7.0 computes the pixel-pack allocation size using signed
    // i32 multiplication internally. Reject sizes outside that safe range
    // before entering the backend API.
    let backend_byte_len = width
        .checked_mul(height)
        .and_then(|pixels| pixels.checked_mul(4))
        .filter(|bytes| *bytes > 0)
        .ok_or_else(|| "capture readback exceeds Smithay's pixel-pack size range".to_owned())?;
    let backend_byte_len = usize::try_from(backend_byte_len)
        .map_err(|_| "capture readback byte length exceeds addressable memory")?;
    let stride = (spec.width() as usize)
        .checked_mul(4)
        .ok_or_else(|| "capture readback stride overflow".to_owned())?;
    let expected_len = stride
        .checked_mul(spec.height() as usize)
        .ok_or_else(|| "capture readback buffer length overflow".to_owned())?;
    if expected_len != backend_byte_len {
        return Err("capture readback size does not match Smithay's pixel-pack size".to_owned());
    }
    let mapped = renderer
        .map_texture(&mapping)
        .map_err(|error| format!("Smithay capture pixel mapping failed: {error}"))?;
    if mapped.len() != expected_len {
        return Err(format!(
            "Smithay capture readback length mismatch: expected {expected_len}, received {}",
            mapped.len()
        ));
    }

    let mut pixels = mapped.to_vec();
    if mapping.flipped() {
        let row_count = usize::try_from(spec.height())
            .map_err(|_| "capture readback height exceeds addressable memory")?;
        let mut row = vec![0_u8; stride];
        for top in 0..(row_count / 2) {
            let bottom = row_count - 1 - top;
            let top_start = top * stride;
            let bottom_start = bottom * stride;
            let (before_bottom, from_bottom) = pixels.split_at_mut(bottom_start);
            row.copy_from_slice(&before_bottom[top_start..top_start + stride]);
            before_bottom[top_start..top_start + stride]
                .copy_from_slice(&from_bottom[..stride]);
            from_bottom[..stride].copy_from_slice(&row);
        }
    }

    Ok(GlesCapturePixels {
        width: spec.width(),
        height: spec.height(),
        stride,
        pixels,
    })
}
