// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Native udev discovery and DRM hotplug lifecycle coordination.

mod activation;
pub(super) mod device;
mod outputs;
mod tracking;
pub(super) mod device_inventory;

use std::{
    io,
    os::fd::AsFd,
    path::PathBuf,
};

use calloop::{generic::Generic, Interest, LoopHandle, Mode};
use smithay::backend::drm::DrmNode;
use udev::{Enumerator, EventType, MonitorBuilder, MonitorSocket};

use super::state::WaylandState;

use self::device::{add_device, changed_device, remove_device};

pub(super) use self::activation::activate_discovered_devices;

/// Returns DRM card nodes assigned to the requested seat.
fn enumerate_seat_drm_devices(seat: &str) -> io::Result<Vec<(DrmNode, PathBuf)>> {
    let mut enumerator = Enumerator::new()?;
    enumerator.match_subsystem("drm")?;
    enumerator.match_sysname("card[0-9]*")?;

    let mut devices = Vec::new();
    for device in enumerator.scan_devices()? {
        let device_seat = device
            .property_value("ID_SEAT")
            .and_then(|value| value.to_str())
            .unwrap_or("seat0");
        if device_seat != seat {
            continue;
        }

        let (Some(device_id), Some(path)) = (device.devnum(), device.devnode()) else {
            continue;
        };
        let node = DrmNode::from_dev_id(device_id).map_err(io::Error::other)?;
        devices.push((node, path.to_path_buf()));
    }

    devices.sort_by(|left, right| left.1.cmp(&right.1));
    Ok(devices)
}

/// Registers native udev monitoring and returns the initial DRM inventory.
///
/// The monitor socket remains owned by the event callback. Calloop watches a
/// duplicated descriptor; event reads happen only after readable readiness.
pub(super) fn register_udev_events(
    loop_handle: &LoopHandle<'_, WaylandState>,
    seat: &str,
) -> io::Result<Vec<(DrmNode, PathBuf)>> {
    let initial_devices = enumerate_seat_drm_devices(seat)?;

    let monitor = MonitorBuilder::new()?
        .match_subsystem("drm")?
        .listen()?;
    let readiness_fd = monitor.as_fd().try_clone_to_owned()?;
    let source = Generic::new(readiness_fd, Interest::READ, Mode::Level);

    loop_handle
        .insert_source(source, move |_, _, state| {
            process_pending_udev_events(&monitor, seat, state);
        })
        .map_err(|_| io::Error::other("Failed to register native udev monitor"))?;

    Ok(initial_devices)
}

/// Drains every queued udev event after the monitor descriptor becomes readable.
fn process_pending_udev_events(
    monitor: &MonitorSocket,
    seat: &str,
    state: &mut WaylandState,
) {
    for event in monitor.iter() {
        let device = event.device();
        if device.subsystem().and_then(|value| value.to_str()) != Some("drm") {
            continue;
        }

        let sysname = device.sysname().and_then(|value| value.to_str()).unwrap_or("");
        if !sysname.starts_with("card")
            || !sysname[4..].chars().all(|character| character.is_ascii_digit())
            || sysname.len() == 4
        {
            continue;
        }

        let device_seat = device
            .property_value("ID_SEAT")
            .and_then(|value| value.to_str())
            .unwrap_or("seat0");
        if device_seat != seat {
            continue;
        }

        let Some(device_id) = device.devnum() else {
            continue;
        };

        let result = match event.event_type() {
            EventType::Add => {
                let Some(path) = device.devnode() else {
                    continue;
                };
                DrmNode::from_dev_id(device_id)
                    .map_err(io::Error::other)
                    .and_then(|node| add_device(state, node, path))
            }
            EventType::Change => DrmNode::from_dev_id(device_id)
                .map_err(io::Error::other)
                .and_then(|node| changed_device(state, node)),
            EventType::Remove => {
                // Resolve removal using the identity retained while the node
                // existed: sysfs may already be gone when this event arrives.
                let identity = state
                    .drm_device_registry
                    .identity_for_device_number(device_id);
                let node = identity.and_then(|identity| {
                    state
                        .udev_inventory
                        .snapshot()
                        .into_iter()
                        .map(|(node, _)| node)
                        .find(|node| {
                            aurea_drm::DrmDeviceIdentity::from_device_number(node.dev_id())
                                == Some(identity)
                        })
                });

                match node {
                    Some(node) => remove_device(state, node),
                    None => Ok(()),
                }
            }
            EventType::Bind | EventType::Unbind | EventType::Unknown => Ok(()),
        };

        if let Err(error) = result {
            eprintln!("AureaOS: native udev DRM lifecycle event failed: {error}");
        }
    }
}
