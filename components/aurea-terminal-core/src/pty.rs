// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal Core
// Copyright (C) 2026 Alessandro Ceccarelli

use std::ffi::CStr;
use std::fs::{File, OpenOptions};
use std::io;
use std::os::fd::{AsRawFd, FromRawFd};

use crate::TerminalSize;

/// Owns the master and slave descriptors for one Unix pseudo-terminal.
pub struct PtyPair {
    master: File,
    slave: Option<File>,
}

impl PtyPair {
    pub fn open(size: TerminalSize) -> io::Result<Self> {
        // Use the POSIX PTY allocation API so no separate libutil link is
        // required. O_CLOEXEC prevents unrelated child processes inheriting
        // the master descriptor across exec.
        // SAFETY: posix_openpt takes only a flags integer.
        let master_fd = unsafe { libc::posix_openpt(libc::O_RDWR | libc::O_NOCTTY | libc::O_CLOEXEC) };
        if master_fd == -1 { return Err(io::Error::last_os_error()); }
        // SAFETY: master_fd is a newly-owned descriptor.
        let master = unsafe { File::from_raw_fd(master_fd) };

        // SAFETY: grantpt and unlockpt operate on the valid master descriptor.
        if unsafe { libc::grantpt(master.as_raw_fd()) } == -1 {
            return Err(io::Error::last_os_error());
        }
        if unsafe { libc::unlockpt(master.as_raw_fd()) } == -1 {
            return Err(io::Error::last_os_error());
        }

        let mut name = [0_i8; 256];
        // SAFETY: name is writable storage and its length is supplied.
        let name_result = unsafe {
            libc::ptsname_r(master.as_raw_fd(), name.as_mut_ptr(), name.len())
        };
        if name_result != 0 {
            // POSIX ptsname_r returns the error number directly; it is not
            // required to copy that value into errno.
            return Err(io::Error::from_raw_os_error(name_result));
        }
        // SAFETY: ptsname_r populated a NUL-terminated path on success.
        let slave_path = unsafe { CStr::from_ptr(name.as_ptr()) };
        let slave = OpenOptions::new().read(true).write(true).open(
            std::path::Path::new(std::ffi::OsStr::from_bytes(slave_path.to_bytes()))
        )?;

        let pair = Self { master, slave: Some(slave) };
        pair.resize(size)?;
        Ok(pair)
    }

    pub(crate) fn master(&self) -> &File { &self.master }
    pub(crate) fn slave(&self) -> &File {
        self.slave.as_ref().expect("PTY slave descriptor already closed")
    }
    pub(crate) fn close_slave(&mut self) { self.slave.take(); }

    pub fn resize(&self, size: TerminalSize) -> io::Result<()> {
        let window = libc::winsize {
            ws_row: size.rows(),
            ws_col: size.columns(),
            ws_xpixel: size.pixel_width(),
            ws_ypixel: size.pixel_height(),
        };
        // SAFETY: ioctl reads the supplied winsize synchronously.
        let result = unsafe { libc::ioctl(self.master.as_raw_fd(), libc::TIOCSWINSZ, &window) };
        if result == -1 { Err(io::Error::last_os_error()) } else { Ok(()) }
    }
}

use std::os::unix::ffi::OsStrExt;

impl AsRawFd for PtyPair {
    fn as_raw_fd(&self) -> std::os::fd::RawFd { self.master.as_raw_fd() }
}
