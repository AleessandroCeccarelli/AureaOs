// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Native udev discovery policy for the primary display GPU.

use std::{io, path::PathBuf};

use udev::{Device, Enumerator};

/// Finds the primary DRM card assigned to a seat.
///
/// Devices are restricted to the DRM `cardN` nodes and filtered by
/// `ID_SEAT` (defaulting to `seat0`, as udev does). A PCI device marked
/// `boot_vga=1` takes precedence; otherwise the first device path in
/// lexical order is selected. Render nodes are intentionally excluded:
/// this function selects a display/KMS device, not a rendering-only node.
pub(super) fn discover_primary_gpu(seat: &str) -> io::Result<Option<PathBuf>> {
    let mut enumerator = Enumerator::new()?;
    enumerator.match_subsystem("drm")?;
    enumerator.match_sysname("card[0-9]*")?;

    let mut devices = enumerator
        .scan_devices()?
        .filter(|device| device.property_value("ID_SEAT").and_then(|value| value.to_str()).unwrap_or("seat0") == seat)
        .collect::<Vec<_>>();

    if let Some(path) = devices
        .iter()
        .filter(|device| has_boot_vga(device))
        .find_map(|device| device.devnode().map(PathBuf::from))
    {
        return Ok(Some(path));
    }

    let mut paths = devices
        .drain(..)
        .filter_map(|device| device.devnode().map(PathBuf::from))
        .collect::<Vec<_>>();
    paths.sort();
    Ok(paths.into_iter().next())
}

fn has_boot_vga(device: &Device) -> bool {
    device
        .parent_with_subsystem(std::path::Path::new("pci"))
        .ok()
        .flatten()
        .and_then(|pci| pci.attribute_value("boot_vga").map(|value| value == "1"))
        .unwrap_or(false)
}
