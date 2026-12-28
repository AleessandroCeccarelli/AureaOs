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

/// Complete, owned native timing fields exposed by drm-rs for one mode.
///
/// This value contains no drm-rs or kernel handle. It can cross into the
/// hardware-independent DRM inventory contract without importing backend types.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct DrmNativeModeTiming {
    clock_khz: u32,
    horizontal_active: u16,
    horizontal_sync_start: u16,
    horizontal_sync_end: u16,
    horizontal_total: u16,
    horizontal_skew: u16,
    vertical_active: u16,
    vertical_sync_start: u16,
    vertical_sync_end: u16,
    vertical_total: u16,
    vertical_scan: u16,
    reported_refresh_hz: u32,
    flags: u32,
    mode_type: u32,
}

impl DrmNativeModeTiming {
    #[allow(clippy::too_many_arguments)]
    pub const fn new(
        clock_khz: u32,
        horizontal_active: u16,
        horizontal_sync_start: u16,
        horizontal_sync_end: u16,
        horizontal_total: u16,
        horizontal_skew: u16,
        vertical_active: u16,
        vertical_sync_start: u16,
        vertical_sync_end: u16,
        vertical_total: u16,
        vertical_scan: u16,
        reported_refresh_hz: u32,
        flags: u32,
        mode_type: u32,
    ) -> Self {
        Self {
            clock_khz, horizontal_active, horizontal_sync_start, horizontal_sync_end,
            horizontal_total, horizontal_skew, vertical_active, vertical_sync_start,
            vertical_sync_end, vertical_total, vertical_scan, reported_refresh_hz,
            flags, mode_type,
        }
    }

    pub const fn clock_khz(self) -> u32 { self.clock_khz }
    pub const fn horizontal_active(self) -> u16 { self.horizontal_active }
    pub const fn horizontal_sync_start(self) -> u16 { self.horizontal_sync_start }
    pub const fn horizontal_sync_end(self) -> u16 { self.horizontal_sync_end }
    pub const fn horizontal_total(self) -> u16 { self.horizontal_total }
    pub const fn horizontal_skew(self) -> u16 { self.horizontal_skew }
    pub const fn vertical_active(self) -> u16 { self.vertical_active }
    pub const fn vertical_sync_start(self) -> u16 { self.vertical_sync_start }
    pub const fn vertical_sync_end(self) -> u16 { self.vertical_sync_end }
    pub const fn vertical_total(self) -> u16 { self.vertical_total }
    pub const fn vertical_scan(self) -> u16 { self.vertical_scan }
    pub const fn reported_refresh_hz(self) -> u32 { self.reported_refresh_hz }
    pub const fn flags(self) -> u32 { self.flags }
    pub const fn mode_type(self) -> u32 { self.mode_type }
}

/// A display timing expressed in logical dimensions plus its optional native record.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct DrmDisplayMode {
    width: u32,
    height: u32,
    refresh_millihz: u32,
    clock_khz: u32,
    horizontal_total: u32,
    vertical_total: u32,
    flags: u32,
    native_timing: Option<DrmNativeModeTiming>,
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
            native_timing: None,
        })
    }

    /// Builds a logical observation while retaining the complete native timing.
    pub const fn with_native_timing(
        refresh_millihz: u32,
        native_timing: DrmNativeModeTiming,
    ) -> Option<Self> {
        if native_timing.horizontal_active == 0
            || native_timing.vertical_active == 0
            || refresh_millihz == 0
        {
            return None;
        }
        Some(Self {
            width: native_timing.horizontal_active as u32,
            height: native_timing.vertical_active as u32,
            refresh_millihz,
            clock_khz: native_timing.clock_khz,
            horizontal_total: native_timing.horizontal_total as u32,
            vertical_total: native_timing.vertical_total as u32,
            flags: native_timing.flags,
            native_timing: Some(native_timing),
        })
    }

    pub const fn native_timing(self) -> Option<DrmNativeModeTiming> {
        self.native_timing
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


/// Snapshot-scoped identity for one connector's native mode inventory.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct DrmModeCatalogIdentity {
    device: crate::DrmDeviceIdentity,
    device_generation: u64,
    connector: DrmConnectorId,
    discovery_revision: u64,
}

impl DrmModeCatalogIdentity {
    pub const fn new(
        device: crate::DrmDeviceIdentity,
        device_generation: u64,
        connector: DrmConnectorId,
        discovery_revision: u64,
    ) -> Option<Self> {
        if device_generation == 0 || discovery_revision == 0 { return None; }
        Some(Self { device, device_generation, connector, discovery_revision })
    }
    pub const fn device(self) -> crate::DrmDeviceIdentity { self.device }
    pub const fn device_generation(self) -> u64 { self.device_generation }
    pub const fn connector(self) -> DrmConnectorId { self.connector }
    pub const fn discovery_revision(self) -> u64 { self.discovery_revision }
}

/// Exact native timing selection carried across the Display/KMS crate boundary.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DrmNativeModeSelection {
    catalog: DrmModeCatalogIdentity,
    snapshot_index: usize,
    width: u32,
    height: u32,
    refresh_millihz: u32,
    timing: DrmNativeModeTiming,
}

impl DrmNativeModeSelection {
    pub const fn new(
        catalog: DrmModeCatalogIdentity,
        snapshot_index: usize,
        width: u32,
        height: u32,
        refresh_millihz: u32,
        timing: DrmNativeModeTiming,
    ) -> Option<Self> {
        if width == 0 || height == 0 || refresh_millihz == 0
            || width != timing.horizontal_active as u32
            || height != timing.vertical_active as u32
        { return None; }
        Some(Self { catalog, snapshot_index, width, height, refresh_millihz, timing })
    }
    pub const fn catalog(self) -> DrmModeCatalogIdentity { self.catalog }
    pub const fn snapshot_index(self) -> usize { self.snapshot_index }
    pub const fn width(self) -> u32 { self.width }
    pub const fn height(self) -> u32 { self.height }
    pub const fn refresh_millihz(self) -> u32 { self.refresh_millihz }
    pub const fn timing(self) -> DrmNativeModeTiming { self.timing }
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
    fn native_timing_is_retained_and_distinguishes_equal_logical_modes() {
        let native = DrmNativeModeTiming::new(
            148_500, 1920, 2008, 2052, 2200, 0, 1080, 1084, 1089, 1125, 0,
            60, 0, 1 << 3,
        );
        let mode = DrmDisplayMode::with_native_timing(60_000, native).unwrap();
        assert_eq!(mode.width(), 1920);
        assert_eq!(mode.height(), 1080);
        assert_eq!(mode.native_timing(), Some(native));
        assert_eq!(mode.native_timing().unwrap().horizontal_sync_start(), 2008);
        assert_eq!(mode.native_timing().unwrap().vertical_sync_end(), 1089);

        let other_native = DrmNativeModeTiming::new(
            148_500, 1920, 2010, 2052, 2200, 0, 1080, 1084, 1089, 1125, 0,
            60, 0, 1 << 3,
        );
        let other_mode = DrmDisplayMode::with_native_timing(60_000, other_native).unwrap();
        assert_ne!(mode, other_mode);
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
