// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2027 Alessandro Ceccarelli

//! Stable identity and generation types for shared providers.

use std::num::NonZeroU64;

/// Stable, opaque provider identity. It is not a transport object path.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ProviderId(String);

impl ProviderId {
    /// Creates a provider identity using lowercase ASCII segments separated by dots.
    pub fn new(value: impl Into<String>) -> Option<Self> {
        let value = value.into();
        let valid = !value.is_empty()
            && value.len() <= 128
            && value.split('.').all(|segment| {
                !segment.is_empty()
                    && segment.bytes().all(|byte| {
                        byte.is_ascii_lowercase()
                            || byte.is_ascii_digit()
                            || byte == b'-'
                            || byte == b'_'
                    })
            });
        valid.then_some(Self(value))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Monotonic generation of one provider's authoritative state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ProviderGeneration(NonZeroU64);

impl ProviderGeneration {
    pub const fn new(value: u64) -> Option<Self> {
        match NonZeroU64::new(value) {
            Some(value) => Some(Self(value)),
            None => None,
        }
    }

    pub const fn get(self) -> u64 {
        self.0.get()
    }
}

/// Semantic version of one provider's public contract.
///
/// This is intentionally independent from the system-policy contract version:
/// providers evolve on their own compatibility schedule.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ProviderContractVersion {
    major: u16,
    minor: u16,
    patch: u16,
}

impl ProviderContractVersion {
    pub const fn new(major: u16, minor: u16, patch: u16) -> Self {
        Self { major, minor, patch }
    }

    pub const fn major(self) -> u16 { self.major }
    pub const fn minor(self) -> u16 { self.minor }
    pub const fn patch(self) -> u16 { self.patch }

    pub const fn is_major_compatible_with(self, required: Self) -> bool {
        self.major == required.major
    }
}
