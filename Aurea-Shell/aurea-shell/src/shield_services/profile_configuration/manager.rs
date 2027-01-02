// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Shield profile resource configuration
// Copyright (C) 2027 Alessandro Ceccarelli

//! Converts stable user-facing Shield profiles into bounded runtime policy.
//!
//! This module is the single source of truth for profile-derived worker,
//! queue and per-scan resource limits. It does not start services or persist
//! preferences; the session supervisor owns those lifecycle decisions.

use std::io;

use aurea_desktop_api::security::{ScanResourceBudget, ShieldProtectionProfile};
use aurea_security::{ScanCoordinatorConfig, ShieldBrokerPolicy};

/// Fully validated resource policy for one Shield protection profile.
pub(super) struct ShieldProfileConfiguration {
    scan_config: ScanCoordinatorConfig,
    broker_policy: ShieldBrokerPolicy,
}

impl ShieldProfileConfiguration {
    /// Builds bounded scan and broker policy for the selected profile.
    pub(super) fn from_profile(
        profile: ShieldProtectionProfile,
    ) -> io::Result<Self> {
        let (workers, queue, cpu_ms, wall_ms, memory_bytes, io_bytes, file_bytes, depth, concurrency) =
            match profile {
                ShieldProtectionProfile::Essential => (
                    1,
                    4,
                    2_000,
                    15_000,
                    16 * 1024 * 1024,
                    32 * 1024 * 1024,
                    32 * 1024 * 1024,
                    4,
                    1,
                ),
                ShieldProtectionProfile::Balanced => (
                    2,
                    8,
                    5_000,
                    30_000,
                    32 * 1024 * 1024,
                    100 * 1024 * 1024,
                    100 * 1024 * 1024,
                    8,
                    2,
                ),
                ShieldProtectionProfile::Advanced => (
                    4,
                    12,
                    10_000,
                    45_000,
                    64 * 1024 * 1024,
                    200 * 1024 * 1024,
                    200 * 1024 * 1024,
                    12,
                    4,
                ),
            };

        let scan_config = ScanCoordinatorConfig::new(workers, queue).map_err(|error| {
            io::Error::other(format!("invalid Shield scan configuration: {error:?}"))
        })?;
        let budget = ScanResourceBudget::new(
            cpu_ms,
            wall_ms,
            memory_bytes,
            io_bytes,
            file_bytes,
            depth,
            concurrency,
        )
        .map_err(|error| {
            io::Error::other(format!("invalid Shield resource budget: {error:?}"))
        })?;

        Ok(Self {
            scan_config,
            broker_policy: ShieldBrokerPolicy::new(budget),
        })
    }

    /// Transfers the validated immutable policies to a service instance.
    pub(super) fn into_parts(self) -> (ScanCoordinatorConfig, ShieldBrokerPolicy) {
        (self.scan_config, self.broker_policy)
    }
}
