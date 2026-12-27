// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Explicit retirement adapter for Display-owned GBM/KMS framebuffer guards.

use aurea_kms::KmsOwnedGbmScanoutFramebuffer;

use crate::{DisplayDeviceRuntime, DisplayFramebufferRetirementError};

/// Concrete per-device retirement path for the owned GBM/KMS scanout guard.
///
/// The framebuffer registry retains the guard when DRM refuses destruction.
/// The backing GBM allocation is released only after the kernel framebuffer
/// registration has been removed successfully.
impl<R> DisplayDeviceRuntime<R, KmsOwnedGbmScanoutFramebuffer> {
    pub fn retire_detached_kms_framebuffers(
        &mut self,
        output: crate::DisplayOutputId,
        generation: u64,
    ) -> Result<(), DisplayFramebufferRetirementError<String>> {
        self.retire_detached_output_framebuffers(output, generation, |guard| {
            match guard.try_destroy() {
                Ok(_backing) => Ok(()),
                Err(error) => {
                    let message = error.message().to_owned();
                    let guard = error.into_guard();
                    Err((guard, message))
                }
            }
        })
    }
}
