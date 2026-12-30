// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Typed admission and descriptor-flag policy for session-managed devices.

use std::{os::fd::AsFd, path::Path};

use rustix::{
    fs::{OFlags, fcntl_getfl, fcntl_setfl},
    io::{FdFlags, fcntl_getfd, fcntl_setfd},
};

use super::{AureaSession, backend::LibseatDevice};
use crate::{SessionDevice, SessionDeviceId, SessionError, SessionResult};

/// Access mode required by a session device consumer.
///
/// This is deliberately not a raw open(2) flag mask. Session validates the
/// access mode actually granted by the selected backend.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionDeviceAccess {
    ReadWrite,
}

impl AureaSession {
    /// Opens a device through the active backend, validates the granted access
    /// mode, establishes the shared nonblocking policy and returns a CLOEXEC
    /// token.
    pub fn open_device(
        &mut self,
        path: impl AsRef<Path>,
        access: SessionDeviceAccess,
    ) -> SessionResult<SessionDevice> {
        if !self.active || self.disable_pending {
            return Err(SessionError::policy(
                "Cannot open a device while the session is inactive or disabling",
            ));
        }

        let next_id = self.next_device_id()?;
        let device = self.backend_open_device(path)?;

        if let Err(error) = prepare_device_descriptor(&device, access) {
            return self.reject_backend_device(device, next_id, error);
        }

        let descriptor = match device.as_fd().try_clone_to_owned() {
            Ok(descriptor) => descriptor,
            Err(error) => {
                return self.reject_backend_device(
                    device,
                    next_id,
                    format!("unable to duplicate session device descriptor: {error}"),
                );
            }
        };

        let (id, identity) = self.register_device(device);
        self.commit_device_id(next_id);

        Ok(SessionDevice::new(
            SessionDeviceId::new(id),
            identity,
            descriptor,
        ))
    }
}

fn prepare_device_descriptor(
    device: &LibseatDevice,
    access: SessionDeviceAccess,
) -> Result<(), String> {
    let current = fcntl_getfl(device)
        .map_err(|error| format!("unable to inspect session device access flags: {error}"))?;

    match access {
        SessionDeviceAccess::ReadWrite if current & OFlags::ACCMODE != OFlags::RDWR => {
            return Err(format!(
                "backend granted incompatible access mode: expected O_RDWR, received {:?}",
                current & OFlags::ACCMODE
            ));
        }
        SessionDeviceAccess::ReadWrite => {}
    }

    let status = current | OFlags::NONBLOCK;
    if status != current {
        fcntl_setfl(device, status)
            .map_err(|error| format!("unable to establish O_NONBLOCK: {error}"))?;
    }

    let descriptor_flags = fcntl_getfd(device)
        .map_err(|error| format!("unable to inspect session descriptor flags: {error}"))?;
    if !descriptor_flags.contains(FdFlags::CLOEXEC) {
        fcntl_setfd(device, descriptor_flags | FdFlags::CLOEXEC)
            .map_err(|error| format!("unable to establish FD_CLOEXEC: {error}"))?;
    }

    let verified_status = fcntl_getfl(device)
        .map_err(|error| format!("unable to verify session device status flags: {error}"))?;
    if !verified_status.contains(OFlags::NONBLOCK) {
        return Err("session device remained blocking after flag configuration".into());
    }

    let verified_descriptor_flags = fcntl_getfd(device)
        .map_err(|error| format!("unable to verify session descriptor flags: {error}"))?;
    if !verified_descriptor_flags.contains(FdFlags::CLOEXEC) {
        return Err("session device remained inheritable after flag configuration".into());
    }

    Ok(())
}
