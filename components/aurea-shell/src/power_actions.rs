// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Temporary safety boundary until the public Power Management service exists.

use std::io;

use aurea_desktop_api::desktop_interaction::PowerAction;

/// Refuses power transitions until the authenticated AureaOS service is available.
///
/// The Launcher must never bypass the confirmation flow or invoke systemd
/// directly. Returning an explicit error keeps the prototype safe rather than
/// powering off or restarting the machine without the agreed user confirmation.
#[allow(dead_code)] // Reserved until the authenticated Power Management service is wired.
pub(crate) fn request(_action: PowerAction) -> io::Result<()> {
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        "AureaOS Power Management service is not available; no power action was executed",
    ))
}

