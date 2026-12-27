// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Linux process identity resolver
// Copyright (C) 2026 Alessandro Ceccarelli

//! Resolves process identity from the kernel procfs view.
//!
//! This adapter is read-only and does not elevate privileges. It is intended
//! to corroborate process metadata attached to trusted kernel event sources;
//! it does not authenticate an event producer or authorize an operation.

use std::{
    error::Error,
    fmt,
    fs::File,
    io::{self, Read},
    os::fd::{FromRawFd, OwnedFd},
    path::PathBuf,
};

use aurea_desktop_api::{application::UnixPeerCredentials, security::SubjectIdentity};

use super::AuditNumericFields;

const PROCFS_ROOT: &str = "/proc";
const MAX_STAT_BYTES: u64 = 4 * 1024;
const MAX_STATUS_BYTES: u64 = 16 * 1024;


/// A process-instance identity pinned to the exact Linux task with a pidfd.
pub struct ResolvedWaylandPeer {
    peer: UnixPeerCredentials,
    process_handle: OwnedFd,
}

impl ResolvedWaylandPeer {
    /// Returns the corroborated kernel peer tuple.
    pub fn peer_credentials(&self) -> UnixPeerCredentials {
        self.peer
    }

    /// Fails if the exact process instance pinned during resolution has exited.
    pub fn ensure_process_alive(&self) -> Result<(), ProcessIdentityError> {
        ensure_pidfd_alive(&self.process_handle)
    }
}

/// Resolves the current kernel-visible identity of a Linux process.
#[derive(Clone, Copy, Debug, Default)]
pub struct LinuxProcessIdentityResolver;

impl LinuxProcessIdentityResolver {
    /// Creates a resolver using the system procfs mount at /proc.
    pub const fn new() -> Self {
        Self
    }

    /// Resolves PID, effective UID/GID and process start time.
    ///
    /// The process start time is the kernel's starttime value from
    /// /proc/<pid>/stat, expressed in clock ticks since boot. The stat
    /// record brackets the status read so a PID change during collection
    /// invalidates the entire snapshot.
    pub fn resolve(&self, pid: u32) -> Result<SubjectIdentity, ProcessIdentityError> {
        self.resolve_snapshot(pid).map(|(identity, _, _)| identity)
    }

    /// Builds the trusted Unix-peer identity tuple from kernel-reported
    /// Wayland socket credentials and a stable, pidfd-pinned procfs snapshot.
    ///
    /// The caller must obtain PID/UID/GID from Wayland's server-side
    /// Client::get_credentials(), never from client protocol data. A mismatch
    /// or process exit fails closed. This helper does not attribute an
    /// installed application; the session and package resolvers must still do
    /// that independently.
    pub fn capture_wayland_peer(
        &self,
        process_id: u32,
        user_id: u32,
        group_id: u32,
    ) -> Result<UnixPeerCredentials, ProcessIdentityError> {
        self.resolve_wayland_peer(process_id, user_id, group_id)
            .map(|resolved| resolved.peer_credentials())
    }

    /// Resolves and retains a pidfd for the exact Wayland peer process instance.
    pub fn resolve_wayland_peer(
        &self,
        process_id: u32,
        user_id: u32,
        group_id: u32,
    ) -> Result<ResolvedWaylandPeer, ProcessIdentityError> {
        let (identity, ids, process_handle) = self.resolve_snapshot(process_id)?;
        if identity.uid() != user_id
            || identity.gid() != group_id
            || ids.effective_uid != user_id
            || ids.effective_gid != group_id
        {
            return Err(ProcessIdentityError::AuditIdentityMismatch);
        }
        ensure_pidfd_alive(&process_handle)?;
        Ok(ResolvedWaylandPeer {
            peer: UnixPeerCredentials {
                process_id,
                user_id,
                group_id,
                process_start_time: identity.process_start_time(),
            },
            process_handle,
        })
    }

    /// Corroborates Audit-reported real/effective IDs against one stable
    /// procfs snapshot. All four IDs and the start time are read within the
    /// same stat/status/stat bracket; a second unbracketed status read would
    /// reintroduce a PID-reuse race.
    pub fn resolve_audit_subject(
        &self,
        fields: AuditNumericFields,
    ) -> Result<Option<SubjectIdentity>, ProcessIdentityError> {
        let Some(pid) = fields.pid() else {
            return Ok(None);
        };
        let (identity, ids, _process_handle) = self.resolve_snapshot(pid)?;
        if fields.uid().is_some_and(|uid| uid != ids.real_uid)
            || fields
                .effective_uid()
                .is_some_and(|uid| uid != ids.effective_uid)
            || fields.gid().is_some_and(|gid| gid != ids.real_gid)
            || fields
                .effective_gid()
                .is_some_and(|gid| gid != ids.effective_gid)
        {
            return Err(ProcessIdentityError::AuditIdentityMismatch);
        }
        Ok(Some(identity))
    }

    pub(super) fn resolve_pinned(
        &self,
        pid: u32,
    ) -> Result<(SubjectIdentity, OwnedFd), ProcessIdentityError> {
        let (identity, _, process_handle) = self.resolve_snapshot(pid)?;
        Ok((identity, process_handle))
    }

    fn resolve_snapshot(
        &self,
        pid: u32,
    ) -> Result<(SubjectIdentity, ProcessIds, OwnedFd), ProcessIdentityError> {
        if pid == 0 || pid > i32::MAX as u32 {
            return Err(ProcessIdentityError::InvalidPid);
        }

        // Pin the kernel process object before consulting numeric /proc paths.
        // A pidfd lets us detect exit of that exact process even if the numeric
        // PID is subsequently reused while metadata is being collected.
        let process_handle = open_pidfd(pid)?;
        ensure_pidfd_alive(&process_handle)?;

        let process_dir = PathBuf::from(PROCFS_ROOT).join(pid.to_string());
        let stat_path = process_dir.join("stat");
        let status_path = process_dir.join("status");

        let initial_start_time = read_start_time(&stat_path)?;
        let ids = read_process_ids(&status_path)?;
        let final_start_time = read_start_time(&stat_path)?;

        if initial_start_time != final_start_time {
            return Err(ProcessIdentityError::ProcessChanged);
        }
        ensure_pidfd_alive(&process_handle)?;

        let identity = SubjectIdentity::new(
            pid,
            ids.effective_uid,
            ids.effective_gid,
            initial_start_time,
        )
        .map_err(|_| ProcessIdentityError::MalformedProcData)?;
        Ok((identity, ids, process_handle))
    }
}

/// Opens a pidfd for the exact process instance currently occupying `pid`.
fn open_pidfd(pid: u32) -> Result<OwnedFd, ProcessIdentityError> {
    // SAFETY: pid is range-checked and flags is zero, as required by pidfd_open.
    let fd =
        unsafe { nix::libc::syscall(nix::libc::SYS_pidfd_open, pid as nix::libc::pid_t, 0u32) };
    if fd < 0 {
        return Err(ProcessIdentityError::Io(io::Error::last_os_error()));
    }

    // SAFETY: a successful pidfd_open returns a new owned file descriptor.
    Ok(unsafe { OwnedFd::from_raw_fd(fd as i32) })
}

/// Fails if the process pinned by pidfd has exited.
pub(super) fn ensure_pidfd_alive(pidfd: &OwnedFd) -> Result<(), ProcessIdentityError> {
    let mut descriptor = nix::libc::pollfd {
        fd: std::os::fd::AsRawFd::as_raw_fd(pidfd),
        events: nix::libc::POLLIN,
        revents: 0,
    };
    loop {
        // SAFETY: descriptor points to one initialized pollfd for this call.
        let result = unsafe { nix::libc::poll(&mut descriptor, 1, 0) };
        if result < 0 {
            let error = io::Error::last_os_error();
            if error.kind() == io::ErrorKind::Interrupted {
                continue;
            }
            return Err(ProcessIdentityError::Io(error));
        }
        if result == 0 {
            return Ok(());
        }
        if descriptor.revents & (nix::libc::POLLIN | nix::libc::POLLHUP | nix::libc::POLLERR) != 0 {
            return Err(ProcessIdentityError::ProcessChanged);
        }
        return Err(ProcessIdentityError::Io(io::Error::other(
            "pidfd returned an unexpected poll event",
        )));
    }
}

fn read_bounded(path: &std::path::Path, limit: u64) -> Result<String, ProcessIdentityError> {
    let file = File::open(path)?;
    let mut contents = String::new();
    file.take(limit + 1).read_to_string(&mut contents)?;
    if contents.len() as u64 > limit {
        return Err(ProcessIdentityError::MalformedProcData);
    }
    Ok(contents)
}

fn read_start_time(path: &std::path::Path) -> Result<u64, ProcessIdentityError> {
    let stat = read_bounded(path, MAX_STAT_BYTES)?;
    let closing_paren = stat
        .rfind(')')
        .ok_or(ProcessIdentityError::MalformedProcData)?;
    let mut fields = stat[closing_paren + 1..].split_whitespace();

    // The first token after the command name is field 3 (state).
    // starttime is field 22, therefore token index 19 here.
    let start_time = fields
        .nth(19)
        .ok_or(ProcessIdentityError::MalformedProcData)?
        .parse::<u64>()
        .map_err(|_| ProcessIdentityError::MalformedProcData)?;

    if start_time == 0 {
        return Err(ProcessIdentityError::MalformedProcData);
    }
    Ok(start_time)
}

#[derive(Clone, Copy)]
struct ProcessIds {
    real_uid: u32,
    effective_uid: u32,
    real_gid: u32,
    effective_gid: u32,
}

fn read_process_ids(path: &std::path::Path) -> Result<ProcessIds, ProcessIdentityError> {
    let status = read_bounded(path, MAX_STATUS_BYTES)?;
    let mut uid = None;
    let mut gid = None;

    for line in status.lines() {
        if let Some(value) = line.strip_prefix("Uid:") {
            uid = Some(parse_process_ids(value)?);
        } else if let Some(value) = line.strip_prefix("Gid:") {
            gid = Some(parse_process_ids(value)?);
        }

        if uid.is_some() && gid.is_some() {
            break;
        }
    }

    let uid = uid.ok_or(ProcessIdentityError::MalformedProcData)?;
    let gid = gid.ok_or(ProcessIdentityError::MalformedProcData)?;
    Ok(ProcessIds {
        real_uid: uid.0,
        effective_uid: uid.1,
        real_gid: gid.0,
        effective_gid: gid.1,
    })
}

fn parse_process_ids(value: &str) -> Result<(u32, u32), ProcessIdentityError> {
    let mut ids = value.split_whitespace();
    let real = ids
        .next()
        .ok_or(ProcessIdentityError::MalformedProcData)?
        .parse::<u32>()
        .map_err(|_| ProcessIdentityError::MalformedProcData)?;
    let effective = ids
        .next()
        .ok_or(ProcessIdentityError::MalformedProcData)?
        .parse::<u32>()
        .map_err(|_| ProcessIdentityError::MalformedProcData)?;
    Ok((real, effective))
}

/// Failure to obtain a stable, well-formed process identity.
#[derive(Debug)]
pub enum ProcessIdentityError {
    InvalidPid,
    Io(io::Error),
    MalformedProcData,
    ProcessChanged,
    AuditIdentityMismatch,
}

impl fmt::Display for ProcessIdentityError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPid => formatter.write_str("PID is outside the valid Linux process ID range"),
            Self::Io(error) => write!(
                formatter,
                "could not read process identity from procfs: {error}"
            ),
            Self::MalformedProcData => formatter
                .write_str("kernel procfs process metadata is malformed or exceeds its size limit"),
            Self::ProcessChanged => {
                formatter.write_str("process exited or PID identity changed during resolution")
            }
            Self::AuditIdentityMismatch => formatter.write_str(
                "Audit-reported real/effective UID/GID does not match the stable procfs process snapshot",
            ),
        }
    }
}

impl Error for ProcessIdentityError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Io(error) => Some(error),
            _ => None,
        }
    }
}

impl From<io::Error> for ProcessIdentityError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

#[cfg(test)]
#[path = "../../tests/unit/linux/process_identity_tests.rs"]
mod tests;
