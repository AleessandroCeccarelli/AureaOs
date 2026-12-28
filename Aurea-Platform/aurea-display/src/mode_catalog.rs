// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Snapshot-scoped bridge from logical desktop modes to native DRM timings.

use aurea_desktop_api::display::DisplayMode;
use aurea_drm::{
    DrmConnectorId, DrmDeviceIdentity, DrmDisplayMode, DrmModeCatalogIdentity,
    DrmNativeModeSelection, DrmNativeModeTiming,
};

/// Identity of the discovery incarnation that produced a native mode catalog.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct DisplayModeCatalogIdentity {
    device: DrmDeviceIdentity,
    device_generation: u64,
    connector: DrmConnectorId,
    discovery_revision: u64,
}

impl DisplayModeCatalogIdentity {
    pub const fn new(
        device: DrmDeviceIdentity,
        device_generation: u64,
        connector: DrmConnectorId,
        discovery_revision: u64,
    ) -> Option<Self> {
        if device_generation == 0 || discovery_revision == 0 {
            return None;
        }
        Some(Self { device, device_generation, connector, discovery_revision })
    }

    pub const fn device(self) -> DrmDeviceIdentity { self.device }
    pub const fn device_generation(self) -> u64 { self.device_generation }
    pub const fn connector(self) -> DrmConnectorId { self.connector }
    pub const fn discovery_revision(self) -> u64 { self.discovery_revision }
}

/// Native timing selected from one exact discovery catalog.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DisplayBoundNativeMode {
    catalog: DisplayModeCatalogIdentity,
    snapshot_index: usize,
    logical_mode: DisplayMode,
    native_timing: DrmNativeModeTiming,
}

impl DisplayBoundNativeMode {
    pub const fn catalog(self) -> DisplayModeCatalogIdentity { self.catalog }
    pub const fn snapshot_index(self) -> usize { self.snapshot_index }
    pub const fn logical_mode(self) -> DisplayMode { self.logical_mode }
    pub const fn native_timing(self) -> DrmNativeModeTiming { self.native_timing }

    /// Converts the Display-owned binding into the dependency-neutral contract
    /// accepted by KMS for final snapshot and generation validation.
    pub fn kms_selection(self) -> DrmNativeModeSelection {
        let catalog = DrmModeCatalogIdentity::new(
            self.catalog.device(),
            self.catalog.device_generation(),
            self.catalog.connector(),
            self.catalog.discovery_revision(),
        ).expect("Display catalog identity is already validated");
        DrmNativeModeSelection::new(
            catalog,
            self.snapshot_index,
            self.logical_mode.width(),
            self.logical_mode.height(),
            self.logical_mode.refresh_millihz(),
            self.native_timing,
        ).expect("catalog logical mode must match its native timing")
    }
}

/// Why a logical mode cannot be bound to one exact native timing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DisplayModeCatalogError {
    MissingNativeTiming { snapshot_index: usize },
    LogicalModeUnavailable,
    AmbiguousLogicalMode { matches: usize },
}

/// Immutable logical/native correspondence for one connector discovery.
#[derive(Debug, Clone)]
pub struct DisplayNativeModeCatalog {
    identity: DisplayModeCatalogIdentity,
    entries: Vec<(DisplayMode, DrmNativeModeTiming)>,
}

impl DisplayNativeModeCatalog {
    /// Builds the catalog without collapsing duplicate logical modes.
    ///
    /// Entries without native DRM timing are rejected: a synthetic logical
    /// value cannot be used to prepare a physical KMS modeset.
    pub fn new(
        identity: DisplayModeCatalogIdentity,
        modes: &[DrmDisplayMode],
    ) -> Result<Self, DisplayModeCatalogError> {
        let mut entries = Vec::with_capacity(modes.len());
        for (snapshot_index, mode) in modes.iter().copied().enumerate() {
            let native = mode.native_timing().ok_or(
                DisplayModeCatalogError::MissingNativeTiming { snapshot_index },
            )?;
            let logical = DisplayMode::new(
                mode.width(),
                mode.height(),
                mode.refresh_millihz(),
            ).expect("validated DRM display mode must form a logical display mode");
            entries.push((logical, native));
        }
        Ok(Self { identity, entries })
    }

    pub const fn identity(&self) -> DisplayModeCatalogIdentity { self.identity }

    /// Returns logical modes in original connector enumeration order.
    pub fn supported_modes(&self) -> Vec<DisplayMode> {
        self.entries.iter().map(|(logical, _)| *logical).collect()
    }

    /// Resolves only a unique logical match; duplicates are never guessed.
    pub fn resolve(
        &self,
        selected: DisplayMode,
    ) -> Result<DisplayBoundNativeMode, DisplayModeCatalogError> {
        let mut matches = self.entries.iter().enumerate()
            .filter(|(_, (logical, _))| *logical == selected);
        let Some((snapshot_index, (_, native_timing))) = matches.next() else {
            return Err(DisplayModeCatalogError::LogicalModeUnavailable);
        };
        if matches.next().is_some() {
            let count = self.entries.iter().filter(|(logical, _)| *logical == selected).count();
            return Err(DisplayModeCatalogError::AmbiguousLogicalMode { matches: count });
        }
        Ok(DisplayBoundNativeMode {
            catalog: self.identity,
            snapshot_index,
            logical_mode: selected,
            native_timing: *native_timing,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn identity() -> DisplayModeCatalogIdentity {
        DisplayModeCatalogIdentity::new(
            DrmDeviceIdentity::from_device_number(0x44).unwrap(),
            3,
            DrmConnectorId::new(7),
            9,
        ).unwrap()
    }

    fn mode(sync_start: u16) -> DrmDisplayMode {
        let native = DrmNativeModeTiming::new(
            148_500, 1920, sync_start, 2052, 2200, 0,
            1080, 1084, 1089, 1125, 0, 60, 0, 1 << 3,
        );
        DrmDisplayMode::with_native_timing(60_000, native).unwrap()
    }

    #[test]
    fn resolves_unique_logical_mode_to_exact_native_record() {
        let catalog = DisplayNativeModeCatalog::new(identity(), &[mode(2008)]).unwrap();
        let logical = catalog.supported_modes()[0];
        let bound = catalog.resolve(logical).unwrap();
        assert_eq!(bound.snapshot_index(), 0);
        assert_eq!(bound.native_timing().horizontal_sync_start(), 2008);
        assert_eq!(bound.catalog(), identity());
    }

    #[test]
    fn refuses_duplicate_logical_modes_with_distinct_native_timings() {
        let catalog = DisplayNativeModeCatalog::new(identity(), &[mode(2008), mode(2010)]).unwrap();
        let logical = catalog.supported_modes()[0];
        assert_eq!(
            catalog.resolve(logical),
            Err(DisplayModeCatalogError::AmbiguousLogicalMode { matches: 2 }),
        );
    }

    #[test]
    fn refuses_modes_without_a_native_record() {
        let logical_only = DrmDisplayMode::new(1920, 1080, 60_000, 148_500, 2200, 1125, 0).unwrap();
        assert_eq!(
            DisplayNativeModeCatalog::new(identity(), &[logical_only]).unwrap_err(),
            DisplayModeCatalogError::MissingNativeTiming { snapshot_index: 0 },
        );
    }
}
