// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal Core
// Copyright (C) 2026 Alessandro Ceccarelli

use std::fs::File;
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
        let mut master_fd = -1;
        let mut slave_fd = -1;
        let window = libc::winsize {
            ws_row: size.rows(),
            ws_col: size.columns(),
            ws_xpixel: size.pixel_width(),
            ws_ypixel: size.pixel_height(),
        };

        // SAFETY: both output pointers refer to initialized local integers and
        // the optional name/termios pointers are null as permitted by openpty.
        let result = unsafe {
            libc::openpty(
                &mut master_fd,
                &mut slave_fd,
                std::ptr::null_mut(),
                std::ptr::null(),
                &window,
            )
        };
        if result == -1 {
            return Err(io::Error::last_os_error());
        }

        // SAFETY: openpty returned two newly-owned descriptors on success.
        let master = unsafe { File::from_raw_fd(master_fd) };
        // SAFETY: openpty returned a distinct newly-owned slave descriptor.
        let slave = unsafe { File::from_raw_fd(slave_fd) };
        Ok(Self {
            master,
            slave: Some(slave),
        })
    }

    pub(crate) fn master(&self) -> &File {
        &self.master
    }
    pub(crate) fn slave(&self) -> &File {
        self.slave.as_ref().expect("PTY slave is closed")
    }

    pub(crate) fn close_slave(&mut self) {
        self.slave.take();
    }

    pub fn resize(&self, size: TerminalSize) -> io::Result<()> {
        let window = libc::winsize {
            ws_row: size.rows(),
            ws_col: size.columns(),
            ws_xpixel: size.pixel_width(),
            ws_ypixel: size.pixel_height(),
        };
        // SAFETY: TIOCSWINSZ reads the provided winsize and does not retain it.
        let result = unsafe { libc::ioctl(self.master.as_raw_fd(), libc::TIOCSWINSZ, &window) };
        if result == -1 {
            Err(io::Error::last_os_error())
        } else {
            Ok(())
        }
    }
}

impl AsRawFd for PtyPair {
    fn as_raw_fd(&self) -> std::os::fd::RawFd {
        self.master.as_raw_fd()
    }
}
