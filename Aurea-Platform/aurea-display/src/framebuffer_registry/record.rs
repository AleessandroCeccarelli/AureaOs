// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! One physical framebuffer guard retained for a presentation-target generation.

use aurea_drm::{DrmDeviceIdentity, DrmFramebufferId};
use aurea_kms::KmsPresentationTargetId;

use crate::DisplayOutputId;

#[derive(Debug)]
pub struct DisplayFramebufferRecord<G> {
    device: DrmDeviceIdentity,
    framebuffer: DrmFramebufferId,
    device_generation: u64,
    presentation_target: KmsPresentationTargetId,
    presentation_target_generation: u64,
    allocation_output: DisplayOutputId,
    allocation_output_generation: u64,
    guard: G,
}

impl<G> DisplayFramebufferRecord<G> {
    pub(crate) const fn new(
        device: DrmDeviceIdentity,
        framebuffer: DrmFramebufferId,
        device_generation: u64,
        presentation_target: KmsPresentationTargetId,
        presentation_target_generation: u64,
        allocation_output: DisplayOutputId,
        allocation_output_generation: u64,
        guard: G,
    ) -> Self {
        Self {
            device,
            framebuffer,
            device_generation,
            presentation_target,
            presentation_target_generation,
            allocation_output,
            allocation_output_generation,
            guard,
        }
    }

    pub const fn device(&self) -> DrmDeviceIdentity {
        self.device
    }
    pub const fn framebuffer(&self) -> DrmFramebufferId {
        self.framebuffer
    }
    pub const fn device_generation(&self) -> u64 {
        self.device_generation
    }
    pub const fn presentation_target(&self) -> KmsPresentationTargetId {
        self.presentation_target
    }
    pub const fn presentation_target_generation(&self) -> u64 {
        self.presentation_target_generation
    }
    /// Logical output that originally allocated this physical framebuffer.
    /// This is allocation provenance, not the owner of later submissions.
    pub const fn allocation_output(&self) -> DisplayOutputId {
        self.allocation_output
    }
    pub const fn allocation_output_generation(&self) -> u64 {
        self.allocation_output_generation
    }
    pub fn guard(&self) -> &G {
        &self.guard
    }
    pub fn guard_mut(&mut self) -> &mut G {
        &mut self.guard
    }
    pub(crate) fn into_parts(
        self,
    ) -> (
        DrmDeviceIdentity,
        DrmFramebufferId,
        u64,
        KmsPresentationTargetId,
        u64,
        DisplayOutputId,
        u64,
        G,
    ) {
        (
            self.device,
            self.framebuffer,
            self.device_generation,
            self.presentation_target,
            self.presentation_target_generation,
            self.allocation_output,
            self.allocation_output_generation,
            self.guard,
        )
    }
}
