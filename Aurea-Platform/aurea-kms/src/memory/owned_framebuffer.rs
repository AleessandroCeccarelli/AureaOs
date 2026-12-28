// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! DRM framebuffer guard that owns its session-derived control descriptor.

use drm::buffer::PlanarBuffer;
use drm::control::{Device as ControlDevice, FbCmd2Flags, framebuffer};

use super::KmsFramebufferDestroyError;

/// A planar framebuffer whose DRM control device is owned by the guard.
///
/// The descriptor must be a duplicate of an already Session-admitted device.
/// This type never opens a device node or creates a Session registration.
pub struct KmsOwnedPlanarFramebuffer<D, B>
where
    D: ControlDevice,
    B: PlanarBuffer,
{
    device: Option<D>,
    handle: Option<framebuffer::Handle>,
    backing: Option<B>,
}

impl<D, B> KmsOwnedPlanarFramebuffer<D, B>
where
    D: ControlDevice,
    B: PlanarBuffer,
{
    /// Registers the allocation and takes ownership of its DRM descriptor.
    pub fn create(device: D, backing: B, use_modifiers: bool) -> Result<Self, String> {
        let has_modifier = backing
            .modifier()
            .is_some_and(|modifier| !matches!(modifier, drm::buffer::DrmModifier::Invalid));
        if use_modifiers != has_modifier {
            return Err("DRM framebuffer modifier flag does not match the backing buffer".into());
        }
        let flags = if use_modifiers {
            FbCmd2Flags::MODIFIERS
        } else {
            FbCmd2Flags::empty()
        };
        let handle = device
            .add_planar_framebuffer(&backing, flags)
            .map_err(|error| error.to_string())?;
        Ok(Self {
            device: Some(device),
            handle: Some(handle),
            backing: Some(backing),
        })
    }

    pub fn handle(&self) -> framebuffer::Handle {
        self.handle
            .expect("live owned framebuffer must own its handle")
    }

    pub fn backing(&self) -> &B {
        self.backing
            .as_ref()
            .expect("live owned framebuffer must own its backing buffer")
    }

    /// Removes the kernel registration before returning the GBM allocation.
    /// On failure, the error retains the complete guard and descriptor.
    pub fn try_destroy(mut self) -> Result<B, KmsFramebufferDestroyError<Self>> {
        let handle = self
            .handle
            .take()
            .expect("live owned framebuffer must own its handle");
        let device = self
            .device
            .as_ref()
            .expect("live owned framebuffer must own its device");
        match device.destroy_framebuffer(handle) {
            Ok(()) => {
                self.device.take();
                Ok(self
                    .backing
                    .take()
                    .expect("live owned framebuffer must own its backing buffer"))
            }
            Err(error) => {
                self.handle = Some(handle);
                Err(KmsFramebufferDestroyError::new(self, error.to_string()))
            }
        }
    }

    pub fn destroy(self) -> Result<B, String> {
        self.try_destroy()
            .map_err(|error| error.message().to_owned())
    }
}

impl<D, B> Drop for KmsOwnedPlanarFramebuffer<D, B>
where
    D: ControlDevice,
    B: PlanarBuffer,
{
    fn drop(&mut self) {
        if let Some(handle) = self.handle.take() {
            let destroyed = self
                .device
                .as_ref()
                .is_some_and(|device| device.destroy_framebuffer(handle).is_ok());
            if destroyed {
                // Release the backing allocation before its owned descriptor.
                self.backing.take();
            } else if let Some(backing) = self.backing.take() {
                // Keep memory unavailable if the kernel may still scan it out.
                std::mem::forget(backing);
            }
        }
        self.device.take();
    }
}
