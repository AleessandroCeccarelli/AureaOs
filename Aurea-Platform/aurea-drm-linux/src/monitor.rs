// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Owner-thread udev monitoring for seat-scoped DRM card hotplug.

use std::{
    ffi::OsString,
    os::fd::{AsFd, BorrowedFd},
    path::PathBuf,
};

use aurea_drm::DrmDeviceIdentity;
use udev::{EventType, MonitorSocket};

use crate::{belongs_to_seat, discovery::is_card_node};

const MAX_EVENTS_PER_DRAIN: usize = 256;

/// Lifecycle action reported by the kernel udev event stream.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DrmCardHotplugAction {
    Added,
    Changed,
    Removed,
    Bound,
    Unbound,
    Unknown,
}

/// One observed DRM card-node event. This is metadata only; it never opens a
/// device or changes Session, Display, or KMS ownership.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DrmCardHotplugEvent {
    pub sequence_number: u64,
    pub action: DrmCardHotplugAction,
    pub identity: Option<DrmDeviceIdentity>,
    pub sysname: OsString,
    pub devnode: Option<PathBuf>,
    pub seat: String,
}

/// Nonblocking udev monitor for DRM card nodes belonging to one seat.
///
/// The socket is deliberately !Send/!Sync through the underlying udev type
/// and must remain on the compositor owner thread. Register a duplicate of
/// its borrowed FD with the existing Calloop loop, then call drain_events
/// from that socket's readable callback.
pub struct DrmCardMonitor {
    seat: String,
    socket: MonitorSocket,
}

impl DrmCardMonitor {
    /// Starts monitoring kernel/udev events for the DRM subsystem.
    pub fn new(seat: impl Into<String>) -> std::io::Result<Self> {
        let seat = seat.into();
        let socket = udev::MonitorBuilder::new()?
            .match_subsystem("drm")?
            .listen()?;
        Ok(Self { seat, socket })
    }

    /// Returns the seat this monitor filters against.
    pub fn seat(&self) -> &str {
        &self.seat
    }

    /// Drains at most 256 queued events, preserving level-triggered readiness
    /// when more events remain. Connector nodes are ignored; only cardN
    /// device nodes can alter the DRM card inventory.
    pub fn drain_events(&self) -> Vec<DrmCardHotplugEvent> {
        self.socket
            .iter()
            .take(MAX_EVENTS_PER_DRAIN)
            .filter_map(|event| {
                let device = event.device();
                if !is_card_node(&device) || !belongs_to_seat(&device, &self.seat) {
                    return None;
                }

                let action = match event.event_type() {
                    EventType::Add => DrmCardHotplugAction::Added,
                    EventType::Change => DrmCardHotplugAction::Changed,
                    EventType::Remove => DrmCardHotplugAction::Removed,
                    EventType::Bind => DrmCardHotplugAction::Bound,
                    EventType::Unbind => DrmCardHotplugAction::Unbound,
                    EventType::Unknown => DrmCardHotplugAction::Unknown,
                };
                let identity = device
                    .devnum()
                    .and_then(|number| DrmDeviceIdentity::from_device_number(number as u64));

                Some(DrmCardHotplugEvent {
                    sequence_number: event.sequence_number(),
                    action,
                    identity,
                    sysname: device.sysname().to_os_string(),
                    devnode: device.devnode().map(PathBuf::from),
                    seat: self.seat.clone(),
                })
            })
            .collect()
    }
}

impl AsFd for DrmCardMonitor {
    fn as_fd(&self) -> BorrowedFd<'_> {
        self.socket.as_fd()
    }
}
