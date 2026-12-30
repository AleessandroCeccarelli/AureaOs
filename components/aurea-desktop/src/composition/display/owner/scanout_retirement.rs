// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop composition
// Copyright (C) 2026 Alessandro Ceccarelli

//! Ordered retirement of a physically detached Display output.

use aurea_display::{
    DisplayOutputId, DisplayOutputRegistry, DisplayRetiredOutput,
    DisplayScanoutDetachedOutput,
};

use super::DisplayDeviceOwner;
use std::io;

impl DisplayDeviceOwner {
    /// Retires one output only after its physical scanout has been disabled.
    ///
    /// The order is deliberate: retire the CRTC mode blob using the
    /// single-use detach evidence, destroy the detached GBM/KMS framebuffer
    /// guards, then retire the logical output generation. Any failure leaves
    /// the remaining Display-owned obligations available for an exact retry.
    pub(crate) fn retire_detached_scanout_output(
        &self,
        registry: &mut DisplayOutputRegistry,
        detached: DisplayScanoutDetachedOutput,
    ) -> io::Result<DisplayRetiredOutput> {
        let output = detached.output.id();
        let generation = detached.output.generation();
        let mut runtime = self.runtime.try_borrow_mut().map_err(|_| {
            io::Error::other("Display runtime is already borrowed during scanout retirement")
        })?;

        runtime
            .retire_detached_active_mode(detached.mode_detach)
            .map_err(|error| {
                io::Error::other(format!(
                    "unable to retire detached CRTC mode blob for output {}: {error}",
                    output.raw()
                ))
            })?;

        runtime
            .retire_detached_kms_framebuffers(output, generation)
            .map_err(|error| {
                io::Error::other(format!(
                    "unable to destroy detached GBM/KMS framebuffers for output {}: {error}",
                    output.raw()
                ))
            })?;

        runtime
            .complete_output_retirement(registry, output, generation)
            .map_err(|error| {
                io::Error::other(format!(
                    "unable to complete logical output retirement for output {}: {error}",
                    output.raw()
                ))
            })
    }

    /// Retries a previously detached output after a mode-blob or framebuffer
    /// destroy failure. Display's retained detached records identify the exact
    /// generation and resource guards; no stale detach evidence is recreated.
    pub(crate) fn retry_detached_scanout_output_retirement(
        &self,
        registry: &mut DisplayOutputRegistry,
        output: DisplayOutputId,
        generation: u64,
    ) -> io::Result<DisplayRetiredOutput> {
        let mut runtime = self.runtime.try_borrow_mut().map_err(|_| {
            io::Error::other("Display runtime is already borrowed during scanout retirement retry")
        })?;

        runtime
            .retry_detached_active_mode_retirement(output, generation)
            .map_err(|error| {
                io::Error::other(format!(
                    "unable to retry detached CRTC mode-blob retirement for output {}: {error}",
                    output.raw()
                ))
            })?;

        runtime
            .retire_detached_kms_framebuffers(output, generation)
            .map_err(|error| {
                io::Error::other(format!(
                    "unable to retry detached GBM/KMS framebuffer retirement for output {}: {error}",
                    output.raw()
                ))
            })?;

        runtime
            .complete_output_retirement(registry, output, generation)
            .map_err(|error| {
                io::Error::other(format!(
                    "unable to complete logical output retirement for output {}: {error}",
                    output.raw()
                ))
            })
    }
}
