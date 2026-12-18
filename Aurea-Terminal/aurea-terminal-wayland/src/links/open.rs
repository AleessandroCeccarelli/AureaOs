// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal links
// Copyright (C) 2026 Alessandro Ceccarelli

//! Opens a URL with the desktop's default handler.

use std::io;
use std::process::{Command, Stdio};

/// Launch `xdg-open url` without waiting for it.
pub fn open_link(url: &str) -> io::Result<()> {
    let mut child = Command::new("xdg-open")
        .arg(url)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    // Reap the launcher in the background so no zombie is left behind.
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}
