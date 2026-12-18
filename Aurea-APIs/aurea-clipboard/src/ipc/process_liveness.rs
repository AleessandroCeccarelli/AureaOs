// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Clipboard IPC process liveness
// Copyright (C) 2026 Alessandro Ceccarelli

//! Linux procfs identity of one application process.
//!
//! A process is identified by PID plus kernel start time, so a recycled PID
//! is never mistaken for the application that originally connected.

use std::{fs, io, path::Path};

/// Returns whether the exact process instance is still running.
pub(super) fn process_is_alive(process_id: u32, process_start_time: u64) -> bool {
    let stat = Path::new("/proc").join(process_id.to_string()).join("stat");
    read_process_start_time(&stat).is_ok_and(|current| current == process_start_time)
}

/// Reads the kernel start time (clock ticks since boot) from a procfs `stat`.
pub(super) fn read_process_start_time(path: &Path) -> io::Result<u64> {
    let stat = fs::read_to_string(path)?;
    if stat.len() > 4 * 1024 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "proc stat exceeds limit",
        ));
    }
    let closing = stat
        .rfind(')')
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "malformed proc stat"))?;
    let start = stat[closing + 1..]
        .split_whitespace()
        .nth(19)
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "proc start time unavailable"))?
        .parse::<u64>()
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "invalid proc start time"))?;
    if start == 0 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "zero proc start time",
        ));
    }
    Ok(start)
}

#[cfg(test)]
#[path = "../../tests/unit/ipc_process_liveness_tests.rs"]
mod tests;
