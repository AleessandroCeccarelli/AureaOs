// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Clipboard history for selections copied through the standard Wayland path.
//!
//! The compositor owns the session Clipboard. When history is enabled it asks
//! the new selection's source for its text, once, on a short-lived worker and
//! hands the bytes to the Clipboard service as a history copy. The live
//! selection itself stays on Smithay's direct application-to-application path.

use std::{
    fs::File,
    io::{self, ErrorKind, Read},
    os::fd::AsRawFd,
    sync::Arc,
    thread,
    time::{Duration, Instant},
};

use aurea_desktop_api::clipboard::{
    CLIPBOARD_TEXT_MIME_TYPES, ClipboardProvider, selection_is_sensitive,
};
use smithay::wayland::selection::SelectionSource;

/// Largest text read for history; longer selections are simply not retained.
const MAX_HISTORY_TEXT_BYTES: u64 = 1024 * 1024;
/// The source must deliver its text within this window.
const HISTORY_READ_DEADLINE: Duration = Duration::from_secs(2);

/// The best text representation the source offers, in preference order.
fn text_mime(offered: &[String]) -> Option<String> {
    CLIPBOARD_TEXT_MIME_TYPES
        .iter()
        .find(|wanted| offered.iter().any(|mime| mime == *wanted))
        .map(|wanted| (*wanted).to_owned())
}

/// Starts a history capture for a new native selection, if history wants it.
pub(super) fn capture_for_history(provider: Arc<dyn ClipboardProvider>, source: &SelectionSource) {
    if !provider.history_capture_enabled() {
        return;
    }
    let offered = source.mime_types();
    if selection_is_sensitive(offered.iter().map(String::as_str)) {
        return;
    }
    let Some(mime) = text_mime(&offered) else {
        return;
    };
    let Ok((reader, writer)) = io::pipe() else {
        return;
    };
    source.send(mime, writer.into());
    let _ = thread::Builder::new()
        .name("aurea-clipboard-history-read".to_owned())
        .spawn(move || {
            if let Some(text) = read_bounded_text(File::from(std::os::fd::OwnedFd::from(reader))) {
                let _ = provider.record_native_text(&text);
            }
        });
}

/// Reads until EOF, bounded in size and time. Returns `None` on any failure.
fn read_bounded_text(mut file: File) -> Option<String> {
    let deadline = Instant::now() + HISTORY_READ_DEADLINE;
    let mut bytes = Vec::new();
    let mut buffer = [0_u8; 8192];
    loop {
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            return None;
        }
        let mut descriptor = libc::pollfd {
            fd: file.as_raw_fd(),
            events: libc::POLLIN,
            revents: 0,
        };
        let timeout_ms = remaining.as_millis().clamp(1, 100) as libc::c_int;
        let ready = unsafe { libc::poll(&mut descriptor, 1, timeout_ms) };
        if ready < 0 {
            if io::Error::last_os_error().kind() == ErrorKind::Interrupted {
                continue;
            }
            return None;
        }
        if ready == 0 {
            continue;
        }
        match file.read(&mut buffer) {
            Ok(0) => break,
            Ok(read) => {
                bytes.extend_from_slice(&buffer[..read]);
                if bytes.len() as u64 > MAX_HISTORY_TEXT_BYTES {
                    return None;
                }
            }
            Err(error) if error.kind() == ErrorKind::Interrupted => continue,
            Err(_) => return None,
        }
    }
    String::from_utf8(bytes)
        .ok()
        .filter(|text| !text.is_empty())
}

#[cfg(test)]
#[path = "../../tests/unit/selection_history_tests.rs"]
mod tests;
