// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop composition
// Copyright (C) 2026 Alessandro Ceccarelli

use aurea_drm::DrmDeviceIdentity;

/// Explicit operational role assigned to a non-primary DRM device.
///
/// The role is configuration intent, not a hardware classification. AureaOS
/// must not infer integrated/discrete/external status from node order or path.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DisplayGpuRole {
    Integrated,
    Discrete,
    External,
}

/// One exact device identity and its explicitly configured operational role.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct DisplayGpuRoleAssignment {
    identity: DrmDeviceIdentity,
    role: DisplayGpuRole,
}

impl DisplayGpuRoleAssignment {
    pub(crate) const fn new(identity: DrmDeviceIdentity, role: DisplayGpuRole) -> Self {
        Self { identity, role }
    }

    pub(crate) const fn identity(self) -> DrmDeviceIdentity {
        self.identity
    }

    pub(crate) const fn role(self) -> DisplayGpuRole {
        self.role
    }
}

/// Immutable GPU admission intent supplied by an authoritative settings or
/// hardware-policy owner. It contains identities, never device paths/handles.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct DisplayGpuRolePolicy {
    secondary: Vec<DisplayGpuRoleAssignment>,
    maximum_admitted_devices: usize,
}

impl DisplayGpuRolePolicy {
    /// Maximum admitted count includes the inventory-selected primary.
    pub(crate) fn new(
        secondary: Vec<DisplayGpuRoleAssignment>,
        maximum_admitted_devices: usize,
    ) -> Self {
        Self {
            secondary,
            maximum_admitted_devices,
        }
    }

    pub(crate) fn secondary(&self) -> &[DisplayGpuRoleAssignment] {
        &self.secondary
    }

    pub(crate) const fn maximum_admitted_devices(&self) -> usize {
        self.maximum_admitted_devices
    }
}
