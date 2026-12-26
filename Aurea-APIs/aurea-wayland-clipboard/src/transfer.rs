// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Shared Wayland Clipboard client adapter
// Copyright (C) 2026 Alessandro Ceccarelli

//! Bounded, cancellable text transfers over data-device pipes.
//!
//! Every transfer runs on a short-lived worker with a deadline and a size
//! limit; nothing here touches a Wayland object.

use std::{
    fs::File,
    io::{Read, Write},
    os::fd::{AsRawFd, FromRawFd, OwnedFd},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

use aurea_desktop_api::clipboard::TextClipboardError;

/// Large enough for the whole 1 000 000 line scrollback of a terminal.
pub(crate) const MAX_TRANSFER_BYTES: usize = 256 * 1024 * 1024;
const TRANSFER_TIMEOUT: Duration = Duration::from_secs(30);
const MAX_ACTIVE_WORKERS: usize = 4;

/// A close-on-exec pipe: `(read end, write end)`.
pub(crate) fn pipe() -> std::io::Result<(File, OwnedFd)> {
    let mut descriptors = [0_i32; 2];
    // SAFETY: `descriptors` is a valid two-element buffer for pipe2.
    if unsafe { libc::pipe2(descriptors.as_mut_ptr(), libc::O_CLOEXEC) } != 0 {
        return Err(std::io::Error::last_os_error());
    }
    // SAFETY: pipe2 succeeded, so both descriptors are open and owned here.
    Ok(unsafe {
        (
            File::from_raw_fd(descriptors[0]),
            OwnedFd::from_raw_fd(descriptors[1]),
        )
    })
}

pub(crate) fn write_bounded_payload(
    mut pipe: File,
    payload: &[u8],
) -> Result<(), TextClipboardError> {
    let deadline = Instant::now() + TRANSFER_TIMEOUT;
    let mut offset = 0;
    while offset < payload.len() {
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            return Err(TextClipboardError::TransferFailed);
        }
        let mut descriptor = libc::pollfd {
            fd: pipe.as_raw_fd(),
            events: libc::POLLOUT,
            revents: 0,
        };
        let timeout_ms = remaining.as_millis().clamp(1, 100) as i32;
        let ready = unsafe { libc::poll(&mut descriptor, 1, timeout_ms) };
        if ready == 0 {
            continue;
        }
        if ready < 0 {
            let error = std::io::Error::last_os_error();
            if error.kind() == std::io::ErrorKind::Interrupted {
                continue;
            }
            return Err(TextClipboardError::TransferFailed);
        }
        let end = (offset + 4096).min(payload.len());
        match pipe.write(&payload[offset..end]) {
            Ok(0) => return Err(TextClipboardError::TransferFailed),
            Ok(written) => offset += written,
            Err(error)
                if error.kind() == std::io::ErrorKind::Interrupted
                    || error.kind() == std::io::ErrorKind::WouldBlock =>
            {
                continue;
            }
            Err(_) => return Err(TextClipboardError::TransferFailed),
        }
    }
    pipe.flush().map_err(|_| TextClipboardError::TransferFailed)
}

/// RAII admission token for one bounded transfer worker.
pub(crate) struct WorkerReservation {
    active: Arc<std::sync::atomic::AtomicUsize>,
}

impl Drop for WorkerReservation {
    fn drop(&mut self) {
        self.active.fetch_sub(1, Ordering::AcqRel);
    }
}

pub(crate) fn reserve_worker(
    active: &Arc<std::sync::atomic::AtomicUsize>,
) -> Result<WorkerReservation, TextClipboardError> {
    active
        .try_update(Ordering::AcqRel, Ordering::Acquire, |current| {
            (current < MAX_ACTIVE_WORKERS).then_some(current + 1)
        })
        .map(|_| WorkerReservation {
            active: Arc::clone(active),
        })
        .map_err(|_| TextClipboardError::Unavailable)
}

pub(crate) fn read_bounded_text(
    mut pipe: File,
    cancellation: &AtomicBool,
) -> Result<String, TextClipboardError> {
    let deadline = Instant::now() + TRANSFER_TIMEOUT;
    let mut bytes = Vec::new();
    let mut chunk = [0_u8; 8192];

    loop {
        if cancellation.load(Ordering::Acquire) {
            return Err(TextClipboardError::Unavailable);
        }
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            return Err(TextClipboardError::TransferFailed);
        }
        let mut descriptor = libc::pollfd {
            fd: pipe.as_raw_fd(),
            events: libc::POLLIN,
            revents: 0,
        };
        let timeout_ms = remaining.as_millis().clamp(1, 100) as i32;
        let ready = unsafe { libc::poll(&mut descriptor, 1, timeout_ms) };
        if ready == 0 {
            continue;
        }
        if ready < 0 {
            let error = std::io::Error::last_os_error();
            if error.kind() == std::io::ErrorKind::Interrupted {
                continue;
            }
            return Err(TextClipboardError::TransferFailed);
        }
        let count = pipe
            .read(&mut chunk)
            .map_err(|_| TextClipboardError::TransferFailed)?;
        if count == 0 {
            break;
        }
        if bytes.len().saturating_add(count) > MAX_TRANSFER_BYTES {
            return Err(TextClipboardError::TransferFailed);
        }
        bytes.extend_from_slice(&chunk[..count]);
    }

    String::from_utf8(bytes).map_err(|_| TextClipboardError::TransferFailed)
}
