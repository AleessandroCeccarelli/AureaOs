// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

//! Shared, internally consistent time context for desktop consumers.

use super::{TimeSyncSnapshot, TimeZoneSnapshot, UnixTime};

/// A coherent view of wall time, the active time zone and synchronization health.
///
/// Consumers such as Lumen, day/night policies, notifications and calendars
/// should use this shared snapshot instead of maintaining independent clocks.
/// The zone offset and DST flag must be resolved for the included instant.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimeContextSnapshot {
    instant: UnixTime,
    time_zone: TimeZoneSnapshot,
    synchronization: TimeSyncSnapshot,
}

impl TimeContextSnapshot {
    pub const fn new(
        instant: UnixTime,
        time_zone: TimeZoneSnapshot,
        synchronization: TimeSyncSnapshot,
    ) -> Self {
        Self {
            instant,
            time_zone,
            synchronization,
        }
    }

    pub const fn instant(&self) -> UnixTime {
        self.instant
    }

    pub const fn time_zone(&self) -> &TimeZoneSnapshot {
        &self.time_zone
    }

    pub const fn synchronization(&self) -> TimeSyncSnapshot {
        self.synchronization
    }
}

/// Read-only source of the shared desktop time context.
pub trait TimeContextProvider: Send + Sync {
    /// Returns a coherent snapshot whose zone rules match its wall-clock instant.
    fn current_snapshot(&self) -> Result<TimeContextSnapshot, TimeContextError>;
}

/// Failure to obtain a usable system time context.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimeContextError {
    Unavailable,
    InconsistentSnapshot,
}

