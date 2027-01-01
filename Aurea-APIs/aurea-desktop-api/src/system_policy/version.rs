// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2027 Alessandro Ceccarelli

//! Explicit version identity for normative system policy contracts.

/// Semantic version of a shared AureaOS policy contract.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ContractVersion {
    major: u16,
    minor: u16,
    patch: u16,
}

impl ContractVersion {
    /// Creates a version from explicit semantic components.
    pub const fn new(major: u16, minor: u16, patch: u16) -> Self {
        Self { major, minor, patch }
    }

    pub const fn major(self) -> u16 { self.major }
    pub const fn minor(self) -> u16 { self.minor }
    pub const fn patch(self) -> u16 { self.patch }

    /// A major mismatch is incompatible; a newer minor/patch may add optional
    /// fields or capabilities but must preserve existing meanings.
    pub const fn is_major_compatible_with(self, other: Self) -> bool {
        self.major == other.major
    }
}

/// Current immutable policy contract version.
pub const SYSTEM_POLICY_API_VERSION: ContractVersion = ContractVersion::new(2, 0, 0);
