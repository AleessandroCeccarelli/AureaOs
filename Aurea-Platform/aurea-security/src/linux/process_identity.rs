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
    path::PathBuf,
};

use aurea_desktop_api::security::SubjectIdentity;

use super::AuditNumericFields;

const PROCFS_ROOT: &str = "/proc";
const MAX_STAT_BYTES: u64 = 4 * 1024;
const MAX_STATUS_BYTES: u64 = 16 * 1024;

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
        self.resolve_snapshot(pid).map(|(identity, _)| identity)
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
        let (identity, ids) = self.resolve_snapshot(pid)?;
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

    fn resolve_snapshot(
        &self,
        pid: u32,
    ) -> Result<(SubjectIdentity, ProcessIds), ProcessIdentityError> {
        if pid == 0 {
            return Err(ProcessIdentityError::InvalidPid);
        }

        let process_dir = PathBuf::from(PROCFS_ROOT).join(pid.to_string());
        let stat_path = process_dir.join("stat");
        let status_path = process_dir.join("status");

        let initial_start_time = read_start_time(&stat_path)?;
        let ids = read_process_ids(&status_path)?;
        let final_start_time = read_start_time(&stat_path)?;

        if initial_start_time != final_start_time {
            return Err(ProcessIdentityError::ProcessChanged);
        }

        let identity = SubjectIdentity::new(
            pid,
            ids.effective_uid,
            ids.effective_gid,
            initial_start_time,
        )
        .map_err(|_| ProcessIdentityError::MalformedProcData)?;
        Ok((identity, ids))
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
            Self::InvalidPid => formatter.write_str("PID zero is not a valid process identity"),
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
