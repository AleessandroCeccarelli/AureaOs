// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

//! Technology-independent contracts for system time and time-zone presentation.
//!
//! This module deliberately does not implement a clock daemon, NTP client,
//! calendar conversion engine or time-zone database. Those belong to system
//! providers. In particular, local civil time must be derived from an IANA
//! time-zone database rather than hard-coded daylight-saving rules.

mod context;
pub use context::{TimeContextError, TimeContextProvider, TimeContextSnapshot};

/// Maximum UTC offset accepted by the IANA time-zone model: 18 hours.
pub const MAX_UTC_OFFSET_SECONDS: i32 = 18 * 60 * 60;

/// A validated IANA time-zone identifier, for example `Europe/Rome`.
///
/// This type validates identifier shape only. Existence and rule resolution
/// must be confirmed by the active time-zone database provider.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct TimeZoneId(String);

/// Errors returned when a time-zone identifier is malformed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimeZoneIdError {
    Empty,
    AbsolutePath,
    InvalidSegment,
    UnsupportedCharacter,
}

impl TimeZoneId {
    /// Validates an IANA-style relative identifier without resolving its rules.
    pub fn new(value: impl Into<String>) -> Result<Self, TimeZoneIdError> {
        let value = value.into();
        if value.is_empty() {
            return Err(TimeZoneIdError::Empty);
        }
        if value.starts_with('/') || value.starts_with('\\') {
            return Err(TimeZoneIdError::AbsolutePath);
        }
        if !value.is_ascii() {
            return Err(TimeZoneIdError::UnsupportedCharacter);
        }

        for segment in value.split('/') {
            if segment.is_empty() || segment == "." || segment == ".." {
                return Err(TimeZoneIdError::InvalidSegment);
            }
            if !segment
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-' | b'+'))
            {
                return Err(TimeZoneIdError::UnsupportedCharacter);
            }
        }

        Ok(Self(value))
    }

    /// Returns the canonical identifier string supplied by the caller.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// A UTC offset in seconds east of UTC, validated to the civil-time range.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UtcOffset {
    seconds: i32,
}

/// Errors returned for offsets outside the supported range.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UtcOffsetError {
    OutOfRange,
}

impl UtcOffset {
    /// Creates an offset between -18:00 and +18:00 inclusive.
    pub const fn from_seconds(seconds: i32) -> Result<Self, UtcOffsetError> {
        if seconds < -MAX_UTC_OFFSET_SECONDS || seconds > MAX_UTC_OFFSET_SECONDS {
            return Err(UtcOffsetError::OutOfRange);
        }
        Ok(Self { seconds })
    }

    /// Returns seconds east of UTC.
    pub const fn seconds(self) -> i32 {
        self.seconds
    }
}

/// Provider-resolved information for a zone at one specific instant.
///
/// The provider must resolve this from its current time-zone database. The
/// offset is not a permanent property of the zone and can change with the date.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimeZoneSnapshot {
    zone: TimeZoneId,
    offset: UtcOffset,
    daylight_saving: Option<bool>,
}

impl TimeZoneSnapshot {
    pub fn new(zone: TimeZoneId, offset: UtcOffset, daylight_saving: Option<bool>) -> Self {
        Self {
            zone,
            offset,
            daylight_saving,
        }
    }

    pub fn zone(&self) -> &TimeZoneId {
        &self.zone
    }

    pub const fn offset(&self) -> UtcOffset {
        self.offset
    }

    /// None means the provider cannot determine DST status for this zone.
    pub const fn daylight_saving(&self) -> Option<bool> {
        self.daylight_saving
    }
}

/// A wall-clock reading expressed as seconds and nanoseconds since the Unix epoch.
///
/// This is an absolute timestamp, independent of the selected display time zone.
/// It must not be used to measure elapsed durations; use a monotonic clock for
/// timeouts, animations, scheduling intervals and performance measurements.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UnixTime {
    seconds: i64,
    nanoseconds: u32,
}

impl UnixTime {
    /// Creates a timestamp with normalized nanoseconds.
    pub const fn new(seconds: i64, nanoseconds: u32) -> Option<Self> {
        if nanoseconds >= 1_000_000_000 {
            return None;
        }
        Some(Self {
            seconds,
            nanoseconds,
        })
    }

    pub const fn seconds(self) -> i64 {
        self.seconds
    }

    pub const fn nanoseconds(self) -> u32 {
        self.nanoseconds
    }
}

/// User-selected synchronization behavior.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TimeSyncPolicy {
    /// Let the configured system time synchronization service manage the clock.
    #[default]
    Automatic,
    /// Do not request network synchronization; allow explicit manual setting.
    Manual,
}

/// Source currently responsible for synchronizing the system wall clock.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TimeSyncSource {
    #[default]
    Unknown,
    NetworkTimeProtocol,
    Manual,
    HardwareClock,
}

/// Synchronization health reported by the system time provider.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TimeSyncStatus {
    #[default]
    Unknown,
    Unsynchronized,
    Synchronizing,
    Synchronized,
    Unavailable,
}

/// Read-only status of the system clock synchronization subsystem.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct TimeSyncSnapshot {
    status: TimeSyncStatus,
    source: TimeSyncSource,
    last_successful_sync_unix_seconds: Option<i64>,
}

impl TimeSyncSnapshot {
    pub const fn new(
        status: TimeSyncStatus,
        source: TimeSyncSource,
        last_successful_sync_unix_seconds: Option<i64>,
    ) -> Self {
        Self {
            status,
            source,
            last_successful_sync_unix_seconds,
        }
    }

    pub const fn status(self) -> TimeSyncStatus {
        self.status
    }

    pub const fn source(self) -> TimeSyncSource {
        self.source
    }

    pub const fn last_successful_sync_unix_seconds(self) -> Option<i64> {
        self.last_successful_sync_unix_seconds
    }
}

/// User-facing clock format preference.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ClockFormat {
    #[default]
    TwentyFourHour,
    TwelveHour,
}

/// User-facing date presentation preference.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DateFormat {
    YearMonthDay,
    MonthDayYear,
    #[default]
    DayMonthYear,
}

/// Preferences for displaying date and time in the desktop shell.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ClockPreferences {
    clock_format: ClockFormat,
    date_format: DateFormat,
    show_seconds: bool,
}

impl ClockPreferences {
    pub const fn new(
        clock_format: ClockFormat,
        date_format: DateFormat,
        show_seconds: bool,
    ) -> Self {
        Self {
            clock_format,
            date_format,
            show_seconds,
        }
    }

    pub const fn clock_format(self) -> ClockFormat {
        self.clock_format
    }

    pub const fn date_format(self) -> DateFormat {
        self.date_format
    }

    pub const fn show_seconds(self) -> bool {
        self.show_seconds
    }
}

