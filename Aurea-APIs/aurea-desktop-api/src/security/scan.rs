// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — event-driven scanning contracts
// Copyright (C) 2026 Alessandro Ceccarelli

//! Resource-bounded, event-driven inspection contracts.
//!
//! These types describe when inspection is requested and the resource budget
//! granted by trusted policy. They do not start workers, inspect files or
//! authorize execution. Platform adapters must enforce the budget.

/// Security-relevant event that requested an inspection.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ScanTrigger {
    FirstExecution,
    ExecutableChanged,
    DownloadCompleted,
    PackageInstalled,
    ExplicitUserRequest,
    IntelligenceGenerationChanged,
}

/// Work class used by policy to assign priority and resource limits.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ScanWorkClass {
    /// Bounded check associated with an attempt to execute an object.
    PreExecution,
    /// Scan explicitly requested by the user or administrator.
    OnDemand,
    /// Low-priority revalidation after intelligence data changes.
    BackgroundRevalidation,
}

/// Resource limits for one inspection job.
///
/// The budget is supplied by trusted platform policy, not by the scanned
/// application or file. Values are hard ceilings for a job; implementations
/// must also enforce a global concurrency and resource budget.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScanResourceBudget {
    cpu_time_limit_ms: u64,
    wall_time_limit_ms: u64,
    memory_limit_bytes: u64,
    io_limit_bytes: u64,
    file_size_limit_bytes: u64,
    archive_depth_limit: u8,
    concurrency_limit: u8,
}

impl ScanResourceBudget {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        cpu_time_limit_ms: u64,
        wall_time_limit_ms: u64,
        memory_limit_bytes: u64,
        io_limit_bytes: u64,
        file_size_limit_bytes: u64,
        archive_depth_limit: u8,
        concurrency_limit: u8,
    ) -> Result<Self, ScanBudgetError> {
        if cpu_time_limit_ms == 0
            || wall_time_limit_ms == 0
            || memory_limit_bytes == 0
            || io_limit_bytes == 0
            || file_size_limit_bytes == 0
            || concurrency_limit == 0
        {
            return Err(ScanBudgetError::ZeroLimit);
        }

        Ok(Self {
            cpu_time_limit_ms,
            wall_time_limit_ms,
            memory_limit_bytes,
            io_limit_bytes,
            file_size_limit_bytes,
            archive_depth_limit,
            concurrency_limit,
        })
    }

    pub const fn cpu_time_limit_ms(self) -> u64 {
        self.cpu_time_limit_ms
    }

    pub const fn wall_time_limit_ms(self) -> u64 {
        self.wall_time_limit_ms
    }

    pub const fn memory_limit_bytes(self) -> u64 {
        self.memory_limit_bytes
    }

    pub const fn io_limit_bytes(self) -> u64 {
        self.io_limit_bytes
    }

    pub const fn file_size_limit_bytes(self) -> u64 {
        self.file_size_limit_bytes
    }

    pub const fn archive_depth_limit(self) -> u8 {
        self.archive_depth_limit
    }

    pub const fn concurrency_limit(self) -> u8 {
        self.concurrency_limit
    }
}

/// A resource budget is invalid or cannot be honored.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScanBudgetError {
    /// A required resource ceiling was set to zero.
    ZeroLimit,
}
