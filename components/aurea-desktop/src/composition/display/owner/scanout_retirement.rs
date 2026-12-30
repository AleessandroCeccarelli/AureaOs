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


    /// Retires a complete set of independently detached outputs as one
    /// logical topology batch. Every physical detach proof is consumed before
    /// resource destruction; the output registry is mutated only after all
    /// selected mode blobs and framebuffer guards have been retired.
    pub(crate) fn retire_detached_scanout_outputs(
        &self,
        registry: &mut DisplayOutputRegistry,
        detached: Vec<DisplayScanoutDetachedOutput>,
    ) -> io::Result<Vec<DisplayRetiredOutput>> {
        if detached.is_empty() {
            return Err(io::Error::other("scanout retirement batch is empty"));
        }

        let mut identities = std::collections::HashSet::with_capacity(detached.len());
        let mut outputs = Vec::with_capacity(detached.len());
        for item in &detached {
            let pair = (item.output.id(), item.output.generation());
            if !identities.insert(pair) {
                return Err(io::Error::other(format!(
                    "duplicate output generation {} in scanout retirement batch",
                    pair.0.raw()
                )));
            }
            outputs.push(pair);
        }
        outputs.sort_unstable_by_key(|(id, _)| *id);

        let mut runtime = self.runtime.try_borrow_mut().map_err(|_| {
            io::Error::other("Display runtime is already borrowed during scanout batch retirement")
        })?;

        // Consume each exact one-shot detach proof before attempting resource
        // destruction. A failed operation is resumed through Display's
        // retained detached records, never by replaying the consumed proof.
        for item in detached {
            let output = item.output.id();
            runtime
                .retire_detached_active_mode(item.mode_detach)
                .map_err(|error| {
                    io::Error::other(format!(
                        "unable to retire detached mode blob for output {}: {error}",
                        output.raw()
                    ))
                })?;
        }

        // Each output is visited once. Shared physical targets retain one
        // internal framebuffer queue; subsequent members observe it completed.
        for (output, generation) in &outputs {
            runtime
                .retire_detached_kms_framebuffers(*output, *generation)
                .map_err(|error| {
                    io::Error::other(format!(
                        "unable to retire detached framebuffers for output {}: {error}",
                        output.raw()
                    ))
                })?;
        }

        runtime
            .complete_output_retirement_batch(registry, &outputs)
            .map_err(|error| {
                io::Error::other(format!(
                    "unable to complete Display output retirement batch: {error}"
                ))
            })
    }

    /// Retries every resource-retirement obligation for a previously detached
    /// batch using Display's retained output/target records.
    pub(crate) fn retry_detached_scanout_outputs_retirement(
        &self,
        registry: &mut DisplayOutputRegistry,
        outputs: &[(DisplayOutputId, u64)],
    ) -> io::Result<Vec<DisplayRetiredOutput>> {
        if outputs.is_empty() {
            return Err(io::Error::other("scanout retirement retry batch is empty"));
        }
        let mut unique = std::collections::HashSet::with_capacity(outputs.len());
        for (output, generation) in outputs {
            if !unique.insert((*output, *generation)) {
                return Err(io::Error::other(format!(
                    "duplicate output generation {} in scanout retirement retry",
                    output.raw()
                )));
            }
        }
        let mut ordered = outputs.to_vec();
        ordered.sort_unstable_by_key(|(id, _)| *id);

        let mut runtime = self.runtime.try_borrow_mut().map_err(|_| {
            io::Error::other("Display runtime is already borrowed during scanout batch retry")
        })?;

        for (output, generation) in &ordered {
            runtime
                .retry_detached_active_mode_retirement(*output, *generation)
                .map_err(|error| {
                    io::Error::other(format!(
                        "unable to retry detached mode-blob retirement for output {}: {error}",
                        output.raw()
                    ))
                })?;
        }
        for (output, generation) in &ordered {
            runtime
                .retire_detached_kms_framebuffers(*output, *generation)
                .map_err(|error| {
                    io::Error::other(format!(
                        "unable to retry detached framebuffer retirement for output {}: {error}",
                        output.raw()
                    ))
                })?;
        }

        runtime
            .complete_output_retirement_batch(registry, &ordered)
            .map_err(|error| {
                io::Error::other(format!(
                    "unable to complete Display output retirement retry batch: {error}"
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
