// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — application API version
// Copyright (C) 2026 Alessandro Ceccarelli

/// Current public application API contract version.
pub const CURRENT_API_VERSION: ApiVersion = ApiVersion::new(1, 2);

/// Major/minor version declared by an application manifest.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ApiVersion {
    pub major: u16,
    pub minor: u16,
}

impl ApiVersion {
    pub const fn new(major: u16, minor: u16) -> Self {
        Self { major, minor }
    }

    /// Requires the same major version and a platform minor version at least
    /// as new as the application's requested minor version.
    pub const fn is_compatible_with(self, platform: Self) -> bool {
        self.major == platform.major && self.minor <= platform.minor
    }
}
