// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! DRM framebuffer registration and lifetime.

use std::{error::Error, fmt};

use drm::buffer::{Buffer, PlanarBuffer};
use drm::control::{Device as ControlDevice, FbCmd2Flags, framebuffer};

/// A failed explicit framebuffer destruction that retains the live guard.
///
/// The caller must keep this value (or recover its guard) until destruction
/// succeeds or the device enters a separately documented fail-closed teardown.
pub struct KmsFramebufferDestroyError<G> {
    guard: G,
    message: String,
}

impl<G> KmsFramebufferDestroyError<G> {
    pub(crate) fn new(guard: G, message: String) -> Self {
        Self { guard, message }
    }

    pub fn message(&self) -> &str {
        &self.message
    }
    pub fn into_guard(self) -> G {
        self.guard
    }
}

impl<G> fmt::Debug for KmsFramebufferDestroyError<G> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("KmsFramebufferDestroyError")
            .field("message", &self.message)
            .finish_non_exhaustive()
    }
}

impl<G> fmt::Display for KmsFramebufferDestroyError<G> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.message)
    }
}

impl<G> Error for KmsFramebufferDestroyError<G> {}

/// A registered DRM framebuffer that keeps its backing buffer alive.
///
/// The backing buffer is owned by this guard and is dropped only after the
/// framebuffer registration is destroyed. Keep the guard alive until KMS has
/// detached the framebuffer from every active plane and scanout completion
/// makes release safe.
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
    /// Registers a single-buffer DRM allocation using the legacy FB API.
    ///
    /// The caller supplies depth and bits-per-pixel appropriate to the format.
    /// This path must not be used for buffers requiring explicit modifiers.
    pub fn create(
        device: &'device D,
        backing: B,
        depth: u32,
        bits_per_pixel: u32,
    ) -> Result<Self, String> {
        let handle = device
            .add_framebuffer(&backing, depth, bits_per_pixel)
            .map_err(|error| error.to_string())?;
        Ok(Self {
            device,
            handle: Some(handle),
            backing: Some(backing),
        })
    }

    /// Returns the kernel framebuffer handle for atomic FB_ID writes.
    pub fn handle(&self) -> framebuffer::Handle {
        self.handle
            .expect("live KMS framebuffer must own its handle")
    }

    /// Borrows the backing buffer while its framebuffer registration is live.
    pub fn backing(&self) -> &B {
        self.backing
            .as_ref()
            .expect("live KMS framebuffer must own its backing buffer")
    }

    /// Destroys the registration and returns the backing buffer.
    /// On failure, the returned error retains this guard and its allocation.
    pub fn try_destroy(mut self) -> Result<B, KmsFramebufferDestroyError<Self>> {
        let handle = self
            .handle
            .take()
            .expect("live KMS framebuffer must own its handle");
        match self.device.destroy_framebuffer(handle) {
            Ok(()) => Ok(self
                .backing
                .take()
                .expect("live KMS framebuffer must own its backing buffer")),
            Err(error) => {
                self.handle = Some(handle);
                Err(KmsFramebufferDestroyError {
                    guard: self,
                    message: error.to_string(),
                })
            }
        }
    }

    /// Compatibility convenience for callers that cannot retain a failed guard.
    /// Prefer `try_destroy` in Display resource ownership paths.
    pub fn destroy(self) -> Result<B, String> {
        self.try_destroy()
            .map_err(|error| error.message().to_owned())
    }
}

impl<D, B> Drop for KmsFramebuffer<'_, D, B>
where
    D: ControlDevice,
    B: Buffer,
{
    fn drop(&mut self) {
        if let Some(handle) = self.handle.take() {
            if self.device.destroy_framebuffer(handle).is_err() {
                // The kernel may still reference this framebuffer. Releasing
                // its backing allocation would permit the allocator to reuse
                // memory that is still eligible for scanout. Prefer a bounded
                // process-lifetime leak over a use-after-free in the display
                // engine when the kernel refuses framebuffer destruction.
                if let Some(backing) = self.backing.take() {
                    std::mem::forget(backing);
                }
            }
        }
    }
}

/// A modifier-aware framebuffer registered through DRM ADDFB2.
///
/// The planar allocation remains owned until the framebuffer registration is
/// destroyed. The caller must pass MODIFIERS exactly when the buffer exposes a
/// valid modifier; this is enforced before the ioctl instead of relying on an
/// assertion inside the external DRM adapter.
pub struct KmsPlanarFramebuffer<'device, D, B>
where
    D: ControlDevice,
    B: PlanarBuffer,
{
    device: &'device D,
    handle: Option<framebuffer::Handle>,
    backing: Option<B>,
}

impl<'device, D, B> KmsPlanarFramebuffer<'device, D, B>
where
    D: ControlDevice,
    B: PlanarBuffer,
{
    /// Registers a planar allocation, including its format, planes and pitches.
    pub fn create(device: &'device D, backing: B, use_modifiers: bool) -> Result<Self, String> {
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
            device,
            handle: Some(handle),
            backing: Some(backing),
        })
    }

    /// Returns the kernel framebuffer handle for atomic FB_ID writes.
    pub fn handle(&self) -> framebuffer::Handle {
        self.handle
            .expect("live KMS planar framebuffer must own its handle")
    }

    /// Borrows the planar allocation while its framebuffer registration is live.
    pub fn backing(&self) -> &B {
        self.backing
            .as_ref()
            .expect("live KMS planar framebuffer must own its backing buffer")
    }

    /// Destroys the registration and returns the planar allocation.
    /// On failure, the returned error retains this guard and its allocation.
    pub fn try_destroy(mut self) -> Result<B, KmsFramebufferDestroyError<Self>> {
        let handle = self
            .handle
            .take()
            .expect("live KMS planar framebuffer must own its handle");
        match self.device.destroy_framebuffer(handle) {
            Ok(()) => Ok(self
                .backing
                .take()
                .expect("live KMS planar framebuffer must own its backing buffer")),
            Err(error) => {
                self.handle = Some(handle);
                Err(KmsFramebufferDestroyError {
                    guard: self,
                    message: error.to_string(),
                })
            }
        }
    }

    /// Compatibility convenience for callers that cannot retain a failed guard.
    /// Prefer `try_destroy` in Display resource ownership paths.
    pub fn destroy(self) -> Result<B, String> {
        self.try_destroy()
            .map_err(|error| error.message().to_owned())
    }
}

impl<D, B> Drop for KmsPlanarFramebuffer<'_, D, B>
where
    D: ControlDevice,
    B: PlanarBuffer,
{
    fn drop(&mut self) {
        if let Some(handle) = self.handle.take() {
            if self.device.destroy_framebuffer(handle).is_err() {
                // Keep the allocation alive if the kernel refuses to remove
                // its framebuffer registration: scanout may still reference it.
                // A process-lifetime leak is safer than returning its memory
                // to the allocator while the display engine may still use it.
                if let Some(backing) = self.backing.take() {
                    std::mem::forget(backing);
                }
            }
        }
    }
}
