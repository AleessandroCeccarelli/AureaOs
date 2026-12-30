// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Explicit retirement adapter for Display-owned GBM/KMS framebuffer guards.

use aurea_kms::{
    KmsOwnedGbmScanoutFramebuffer, KmsPresentation, KmsTokenPageFlipCompletion,
};

use crate::{DisplayDeviceRuntime, DisplayFramebufferRetirementError};

/// Concrete per-device retirement path for the owned GBM/KMS scanout guard.
///
/// The framebuffer registry retains the guard when DRM refuses destruction.
/// The backing GBM allocation is released only after the kernel framebuffer
/// registration has been removed successfully.
impl<R> DisplayDeviceRuntime<R, KmsOwnedGbmScanoutFramebuffer> {
    /// Retires the prior GBM/KMS framebuffer after its exact page-flip
    /// completion. The output remains active and the backing allocation is
    /// returned only after DRM framebuffer destruction succeeds.
    pub fn retire_completed_kms_framebuffer(
        &mut self,
        completion: KmsTokenPageFlipCompletion,
        presentation: KmsPresentation,
    ) -> Result<bool, DisplayFramebufferRetirementError<String>> {
        self.retire_completed_framebuffer(completion, presentation, |guard| {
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

    /// Retries normal frame-replacement framebuffer destruction. Failed
    /// destroys retain their exact guard and queue entry in Display.
    pub fn retry_completed_kms_framebuffer_retirements(
        &mut self,
    ) -> Result<usize, DisplayFramebufferRetirementError<String>> {
        self.retry_completed_framebuffer_retirements(|guard| {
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

    /// Retries lifecycle accounting after DRM framebuffer destruction already
    /// succeeded. This never repeats the irreversible framebuffer destroy.
    pub fn retry_completed_kms_framebuffer_lease_releases(
        &mut self,
    ) -> Result<usize, aurea_kms::DrmDeviceLifecycleError> {
        self.retry_completed_framebuffer_lease_releases()
    }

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
