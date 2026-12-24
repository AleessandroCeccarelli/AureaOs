// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! DRM framebuffer registration and lifetime.

use drm::buffer::Buffer;
use drm::control::{framebuffer, Device as ControlDevice};

/// A registered DRM framebuffer that keeps its backing buffer alive.
///
/// The backing buffer is owned by this guard and is dropped only after the
/// framebuffer registration is destroyed. The caller must additionally keep
/// the guard alive until KMS has detached the framebuffer from every active
/// plane and the corresponding scanout completion has been received.
pub struct KmsFramebuffer<'device, D, B>
where
    D: ControlDevice,
    B: Buffer,
{
    device: &'device D,
    handle: Option<framebuffer::Handle>,
    backing: Option<B>,
}

impl<'device, D, B> KmsFramebuffer<'device, D, B>
where
    D: ControlDevice,
    B: Buffer,
{
    /// Registers an existing DRM-compatible buffer as a framebuffer.
    ///
    /// The caller supplies depth and bits-per-pixel appropriate to the buffer
    /// format. Modifier-aware buffers require a separate planar registration
    /// path and explicit format/modifier validation.
    pub fn create(
        device: &'device D,
        backing: B,
        depth: u32,
        bits_per_pixel: u32,
    ) -> Result<Self, String> {
        let handle = device.add_framebuffer(&backing, depth, bits_per_pixel)
            .map_err(|error| error.to_string())?;
        if u32::from(handle) == 0 {
            return Err("kernel returned a zero DRM framebuffer handle".into());
        }
        Ok(Self { device, handle: Some(handle), backing: Some(backing) })
    }

    /// Returns the kernel framebuffer handle for atomic FB_ID writes.
    pub fn handle(&self) -> framebuffer::Handle {
        self.handle.expect("live KMS framebuffer must own its handle")
    }

    /// Borrows the backing buffer while its framebuffer registration is live.
    pub fn backing(&self) -> &B {
        self.backing.as_ref().expect("live KMS framebuffer must own its backing buffer")
    }

    /// Destroys the framebuffer registration and returns the backing buffer.
    ///
    /// Call only after no active plane references the framebuffer. On failure,
    /// the guard remains responsible for retrying destruction during Drop.
    pub fn destroy(mut self) -> Result<B, String> {
        let handle = self.handle.take().expect("live KMS framebuffer must own its handle");
        match self.device.destroy_framebuffer(handle) {
            Ok(()) => Ok(self.backing.take().expect("live KMS framebuffer must own its backing buffer")),
            Err(error) => {
                self.handle = Some(handle);
                Err(error.to_string())
            }
        }
    }
}

impl<D, B> Drop for KmsFramebuffer<'_, D, B>
where
    D: ControlDevice,
    B: Buffer,
{
    fn drop(&mut self) {
        if let Some(handle) = self.handle.take() {
            let _ = self.device.destroy_framebuffer(handle);
        }
    }
}
