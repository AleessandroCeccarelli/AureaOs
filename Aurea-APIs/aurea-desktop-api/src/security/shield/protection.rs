// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shield user protection preferences
// Copyright (C) 2026 Alessandro Ceccarelli

//! Stable user preference contract for the optional Aurea Shield layer.
//!
//! Disabling Aurea Shield never implies disabling Linux or Fedora security
//! controls such as SELinux, Unix permissions, seccomp or systemd sandboxing.
//! This type stores preferences only; trusted service orchestration and
//! persistent storage are implemented by the platform service.

/// Resource posture for Aurea Shield's additional monitoring and scanning.
#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq)]
pub enum ShieldProtectionProfile {
    /// Minimize additional background work on resource-constrained systems.
    Essential,
    /// Balanced default for general desktop systems.
    #[default]
    Balanced,
    /// Permit more intensive, still bounded and preemptible analysis.
    Advanced,
}

/// User-selected state for the additional Aurea Shield protection layer.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ShieldProtectionSettings {
    enabled: bool,
    profile: ShieldProtectionProfile,
}

impl ShieldProtectionSettings {
    /// New installations start protected with the balanced resource profile.
    pub const fn default_enabled() -> Self {
        Self {
            enabled: true,
            profile: ShieldProtectionProfile::Balanced,
        }
    }

    pub const fn new(enabled: bool, profile: ShieldProtectionProfile) -> Self {
        Self { enabled, profile }
    }

    pub const fn is_enabled(self) -> bool {
        self.enabled
    }

    pub const fn profile(self) -> ShieldProtectionProfile {
        self.profile
    }

    pub const fn with_enabled(self, enabled: bool) -> Self {
        Self { enabled, ..self }
    }

    pub const fn with_profile(self, profile: ShieldProtectionProfile) -> Self {
        Self { profile, ..self }
    }
}

impl Default for ShieldProtectionSettings {
    fn default() -> Self {
        Self::default_enabled()
    }
}
