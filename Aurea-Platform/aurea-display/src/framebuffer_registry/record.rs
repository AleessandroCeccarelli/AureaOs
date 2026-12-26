// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! One framebuffer guard retained for an exact output generation.

use aurea_drm::{DrmDeviceIdentity, DrmFramebufferId};

use crate::DisplayOutputId;

#[derive(Debug)]
pub struct DisplayFramebufferRecord<G> {
    device: DrmDeviceIdentity,
    framebuffer: DrmFramebufferId,
    output: DisplayOutputId,
    output_generation: u64,
    guard: G,
}

impl<G> DisplayFramebufferRecord<G> {
    pub(crate) const fn new(
        device: DrmDeviceIdentity,
        framebuffer: DrmFramebufferId,
        output: DisplayOutputId,
        output_generation: u64,
        guard: G,
    ) -> Self {
        Self {
            device,
            framebuffer,
            output,
            output_generation,
            guard,
        }
    }

    pub const fn device(&self) -> DrmDeviceIdentity {
        self.device
    }
    pub const fn framebuffer(&self) -> DrmFramebufferId {
        self.framebuffer
    }
    pub const fn output(&self) -> DisplayOutputId {
        self.output
    }
    pub const fn output_generation(&self) -> u64 {
        self.output_generation
    }
    pub fn guard(&self) -> &G {
        &self.guard
    }
    pub fn guard_mut(&mut self) -> &mut G {
        &mut self.guard
    }
    pub(crate) fn into_parts(
        self,
    ) -> (DrmDeviceIdentity, DrmFramebufferId, DisplayOutputId, u64, G) {
        (
            self.device,
            self.framebuffer,
            self.output,
            self.output_generation,
            self.guard,
        )
    }
}
