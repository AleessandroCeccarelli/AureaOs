// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Shield scan object registry
// Copyright (C) 2026 Alessandro Ceccarelli

//! In-memory broker-owned registry of already-open read-only file objects.
//!
//! This registry accepts descriptors, never paths. The trusted IPC layer must
//! authenticate the peer and construct ScanPeerIdentity from kernel credentials.

use std::{collections::HashMap, io, os::fd::OwnedFd, sync::Mutex};

use aurea_desktop_api::security::ScanObjectHandle;
use nix::{
    fcntl::{FcntlArg, OFlag, fcntl},
    sys::stat::{SFlag, fstat},
    unistd::dup,
};

use super::client::{ScanObjectResolver, ScanPeerIdentity};

const MAX_OBJECTS_PER_PROCESS: usize = 64;

struct RegisteredObject {
    descriptor: OwnedFd,
    owner: ScanPeerIdentity,
}

/// Broker-owned object handles. Handles are random, process-local and revocable.
pub struct ScanObjectRegistry {
    objects: Mutex<HashMap<ScanObjectHandle, RegisteredObject>>,
    max_objects: usize,
}

impl ScanObjectRegistry {
    pub fn new() -> Self {
        Self {
            objects: Mutex::new(HashMap::new()),
            max_objects: 4096,
        }
    }

    pub fn with_capacity(max_objects: usize) -> io::Result<Self> {
        if max_objects == 0 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "scan object registry capacity must be non-zero",
            ));
        }
        Ok(Self {
            objects: Mutex::new(HashMap::with_capacity(max_objects)),
            max_objects,
        })
    }

    /// Registers an already-open read-only regular file and returns its opaque handle.
    pub fn register_readonly(
        &self,
        owner: ScanPeerIdentity,
        descriptor: OwnedFd,
    ) -> io::Result<ScanObjectHandle> {
        owner.ensure_alive()?;
        let flags = fcntl(&descriptor, FcntlArg::F_GETFL).map_err(errno_to_io)?;
        if flags & 0b11 != 0 || OFlag::from_bits_truncate(flags).contains(OFlag::O_PATH) {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "scan object descriptor must be readable and opened without write access",
            ));
        }

        let metadata = fstat(&descriptor).map_err(errno_to_io)?;
        if !SFlag::from_bits_truncate(metadata.st_mode).contains(SFlag::S_IFREG) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "only regular files can be registered for scanning",
            ));
        }

        let mut objects = self
            .objects
            .lock()
            .map_err(|_| io::Error::other("scan object registry is poisoned"))?;

        if objects.len() >= self.max_objects {
            return Err(io::Error::new(
                io::ErrorKind::StorageFull,
                "scan object registry is full",
            ));
        }
        let process_objects = objects
            .values()
            .filter(|registered| registered.owner.pid() == owner.pid())
            .count();
        if process_objects >= MAX_OBJECTS_PER_PROCESS {
            return Err(io::Error::new(
                io::ErrorKind::StorageFull,
                "scan object registry process quota is full",
            ));
        }

        let mut selected = None;
        for _ in 0..8 {
            let mut bytes = [0_u8; 16];
            getrandom::fill(&mut bytes)
                .map_err(|_| io::Error::other("secure random source unavailable"))?;
            let handle = ScanObjectHandle::new(bytes)
                .map_err(|_| io::Error::other("invalid generated scan object handle"))?;
            if !objects.contains_key(&handle) {
                selected = Some(handle);
                break;
            }
        }

        let handle = selected.ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::AlreadyExists,
                "could not allocate a unique scan object handle",
            )
        })?;
        owner.ensure_alive()?;
        objects.insert(handle, RegisteredObject { descriptor, owner });
        Ok(handle)
    }

    /// Revokes a handle only when requested by its owning authenticated peer.
    pub fn revoke_for_peer(
        &self,
        handle: ScanObjectHandle,
        peer: ScanPeerIdentity,
    ) -> io::Result<bool> {
        let mut objects = self
            .objects
            .lock()
            .map_err(|_| io::Error::other("scan object registry is poisoned"))?;
        match objects.get(&handle) {
            Some(registered) if registered.owner == peer => Ok(objects.remove(&handle).is_some()),
            Some(_) => Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "scan object handle belongs to another peer process",
            )),
            None => Ok(false),
        }
    }

    /// Revokes a handle and closes the registry's descriptor.
    pub fn revoke(&self, handle: ScanObjectHandle) -> io::Result<bool> {
        let mut objects = self
            .objects
            .lock()
            .map_err(|_| io::Error::other("scan object registry is poisoned"))?;
        Ok(objects.remove(&handle).is_some())
    }

    pub fn is_empty(&self) -> io::Result<bool> {
        let objects = self
            .objects
            .lock()
            .map_err(|_| io::Error::other("scan object registry is poisoned"))?;
        Ok(objects.is_empty())
    }

    pub fn len(&self) -> io::Result<usize> {
        let objects = self
            .objects
            .lock()
            .map_err(|_| io::Error::other("scan object registry is poisoned"))?;
        Ok(objects.len())
    }
}

impl ScanObjectResolver for ScanObjectRegistry {
    fn resolve_readonly(
        &self,
        object: ScanObjectHandle,
        peer: ScanPeerIdentity,
    ) -> io::Result<OwnedFd> {
        peer.ensure_alive()?;
        let objects = self
            .objects
            .lock()
            .map_err(|_| io::Error::other("scan object registry is poisoned"))?;
        let registered = objects.get(&object).ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::NotFound,
                "scan object handle is unknown or revoked",
            )
        })?;
        if registered.owner != peer {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "scan object handle belongs to another peer process",
            ));
        }

        let descriptor = dup(&registered.descriptor).map_err(errno_to_io)?;
        peer.ensure_alive()?;
        Ok(descriptor)
    }
}

fn errno_to_io(error: nix::errno::Errno) -> io::Error {
    io::Error::from_raw_os_error(error as i32)
}

impl Default for ScanObjectRegistry {
    fn default() -> Self {
        Self::new()
    }
}
