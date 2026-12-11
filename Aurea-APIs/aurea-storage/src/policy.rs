// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Storage Infrastructure
// Copyright (C) 2026 Alessandro Ceccarelli

//! Resource limits applied consistently before backend operations.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StorageLimits {
    pub maximum_record_bytes: u64,
    pub maximum_archive_bytes: u64,
    pub maximum_scan_records: u32,
}

impl Default for StorageLimits {
    fn default() -> Self {
        Self {
            maximum_record_bytes: 16 * 1024 * 1024,
            maximum_archive_bytes: 512 * 1024 * 1024,
            maximum_scan_records: 512,
        }
    }
}
