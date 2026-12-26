// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Hardware-independent identifiers and observations for native DRM resources.
//!
//! These types describe kernel DRM objects without exposing a backend or
//! compositor-framework handle. They are inventory data, not open resources.

macro_rules! resource_id {
    ($name:ident, $description:literal) => {
        #[doc = $description]
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
        pub struct $name(u32);

        impl $name {
            /// Creates an identifier from the kernel-reported object id.
            pub const fn new(raw: u32) -> Self {
                Self(raw)
            }

            /// Returns the kernel-reported object id.
            pub const fn raw(self) -> u32 {
                self.0
            }
        }
    };
}

resource_id!(DrmConnectorId, "A kernel DRM connector object identifier.");
resource_id!(DrmCrtcId, "A kernel DRM CRTC object identifier.");
resource_id!(DrmPlaneId, "A kernel DRM plane object identifier.");
resource_id!(
    DrmFramebufferId,
    "A kernel DRM framebuffer object identifier."
);

/// A display timing expressed in the units reported by DRM.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct DrmDisplayMode {
    width: u32,
    height: u32,
    refresh_millihz: u32,
    clock_khz: u32,
    horizontal_total: u32,
    vertical_total: u32,
    flags: u32,
}

impl DrmDisplayMode {
    /// Creates a timing observation from the kernel-reported mode fields.
    pub const fn new(
        width: u32,
        height: u32,
        refresh_millihz: u32,
        clock_khz: u32,
        horizontal_total: u32,
        vertical_total: u32,
        flags: u32,
    ) -> Option<Self> {
        if width == 0 || height == 0 || refresh_millihz == 0 {
            return None;
        }
        Some(Self {
            width,
            height,
            refresh_millihz,
            clock_khz,
            horizontal_total,
            vertical_total,
            flags,
        })
    }

    pub const fn width(self) -> u32 {
        self.width
    }
    pub const fn height(self) -> u32 {
        self.height
    }
    pub const fn refresh_millihz(self) -> u32 {
        self.refresh_millihz
    }
    pub const fn clock_khz(self) -> u32 {
        self.clock_khz
    }
    pub const fn horizontal_total(self) -> u32 {
        self.horizontal_total
    }
    pub const fn vertical_total(self) -> u32 {
        self.vertical_total
    }
    pub const fn flags(self) -> u32 {
        self.flags
    }
}

/// Connection state reported for a physical connector.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DrmConnectorStatus {
    Connected,
    Disconnected,
    Unknown,
}

/// Connector capabilities and timings observed during one resource scan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DrmConnectorResources {
    connector: DrmConnectorId,
    status: DrmConnectorStatus,
    encoders: Vec<u32>,
    modes: Vec<DrmDisplayMode>,
    current_mode: Option<DrmDisplayMode>,
}

impl DrmConnectorResources {
    pub fn new(
        connector: DrmConnectorId,
        status: DrmConnectorStatus,
        encoders: Vec<u32>,
        modes: Vec<DrmDisplayMode>,
        current_mode: Option<DrmDisplayMode>,
    ) -> Self {
        Self {
            connector,
            status,
            encoders,
            modes,
            current_mode,
        }
    }

    pub const fn connector(&self) -> DrmConnectorId {
        self.connector
    }
    pub const fn status(&self) -> DrmConnectorStatus {
        self.status
    }
    pub fn encoders(&self) -> &[u32] {
        &self.encoders
    }
    pub fn modes(&self) -> &[DrmDisplayMode] {
        &self.modes
    }
    pub const fn current_mode(&self) -> Option<DrmDisplayMode> {
        self.current_mode
    }
}

/// Resource inventory observed from one opened DRM device.
///
/// The snapshot owns values only. It does not own file descriptors, kernel
/// object lifetimes, scanout buffers, event sources or display policy.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DrmResourceSnapshot {
    connectors: Vec<DrmConnectorResources>,
    crtcs: Vec<DrmCrtcId>,
    planes: Vec<DrmPlaneId>,
}

impl DrmResourceSnapshot {
    pub fn new(
        connectors: Vec<DrmConnectorResources>,
        crtcs: Vec<DrmCrtcId>,
        planes: Vec<DrmPlaneId>,
    ) -> Self {
        Self {
            connectors,
            crtcs,
            planes,
        }
    }

    pub fn connectors(&self) -> &[DrmConnectorResources] {
        &self.connectors
    }
    pub fn crtcs(&self) -> &[DrmCrtcId] {
        &self.crtcs
    }
    pub fn planes(&self) -> &[DrmPlaneId] {
        &self.planes
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resource_identifiers_remain_type_distinct_and_round_trip() {
        let connector = DrmConnectorId::new(17);
        let crtc = DrmCrtcId::new(17);
        assert_eq!(connector.raw(), 17);
        assert_eq!(crtc.raw(), 17);
        assert_ne!(format!("{connector:?}"), format!("{crtc:?}"));
    }

    #[test]
    fn invalid_display_dimensions_or_refresh_are_rejected() {
        assert!(DrmDisplayMode::new(0, 1080, 60_000, 148_500, 2200, 1125, 0).is_none());
        assert!(DrmDisplayMode::new(1920, 1080, 0, 148_500, 2200, 1125, 0).is_none());
        assert!(DrmDisplayMode::new(1920, 1080, 60_000, 148_500, 2200, 1125, 0).is_some());
    }

    #[test]
    fn resource_snapshot_is_an_owned_observation() {
        let mode = DrmDisplayMode::new(1920, 1080, 60_000, 148_500, 2200, 1125, 0).unwrap();
        let connector = DrmConnectorResources::new(
            DrmConnectorId::new(3),
            DrmConnectorStatus::Connected,
            vec![8],
            vec![mode],
            Some(mode),
        );
        let snapshot = DrmResourceSnapshot::new(
            vec![connector],
            vec![DrmCrtcId::new(8)],
            vec![DrmPlaneId::new(12)],
        );
        assert_eq!(snapshot.connectors()[0].current_mode(), Some(mode));
        assert_eq!(snapshot.crtcs()[0].raw(), 8);
        assert_eq!(snapshot.planes()[0].raw(), 12);
    }
}
