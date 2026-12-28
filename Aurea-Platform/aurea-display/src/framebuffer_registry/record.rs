// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! One framebuffer guard retained for an exact output generation.

use aurea_drm::{DrmDeviceIdentity, DrmFramebufferId};
use aurea_kms::KmsPresentationTargetId;

use crate::DisplayOutputId;

#[derive(Debug)]
pub struct DisplayFramebufferRecord<G> {
    device: DrmDeviceIdentity,
    framebuffer: DrmFramebufferId,
    presentation_target: KmsPresentationTargetId,
    presentation_target_generation: u64,
    source_output: DisplayOutputId,
    source_output_generation: u64,
    guard: G,
}

impl<G> DisplayFramebufferRecord<G> {
    pub(crate) const fn new(
        device: DrmDeviceIdentity,
        framebuffer: DrmFramebufferId,
        presentation_target: KmsPresentationTargetId,
        presentation_target_generation: u64,
        source_output: DisplayOutputId,
        source_output_generation: u64,
        guard: G,
    ) -> Self {
        Self {
            device,
            framebuffer,
            presentation_target,
            presentation_target_generation,
            source_output,
            source_output_generation,
            guard,
        }
    }

    pub const fn device(&self) -> DrmDeviceIdentity {
        self.device
    }
    pub const fn framebuffer(&self) -> DrmFramebufferId {
        self.framebuffer
    }
    pub const fn presentation_target(&self) -> KmsPresentationTargetId {
        self.presentation_target
    }
    pub const fn presentation_target_generation(&self) -> u64 {
        self.presentation_target_generation
    }
    pub const fn source_output(&self) -> DisplayOutputId {
        self.source_output
    }
    pub const fn source_output_generation(&self) -> u64 {
        self.source_output_generation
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
        KmsPresentationTargetId,
        u64,
        DisplayOutputId,
        u64,
        G,
    ) {
        (
            self.device,
            self.framebuffer,
            self.presentation_target,
            self.presentation_target_generation,
            self.source_output,
            self.source_output_generation,
            self.guard,
        )
    }
}
