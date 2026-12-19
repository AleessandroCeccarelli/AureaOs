// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Flatpak display-server policy
// Copyright (C) 2026 Alessandro Ceccarelli

//! AureaOS is Wayland-only: no X11 session and no XWayland. This module
//! decides, from a Flatpak application's metadata, whether the application
//! can be shown on that desktop, so an installer or launcher can refuse
//! X11-only applications before the user installs something that can never
//! open a window.
//!
//! Rules, from the `[Context] sockets=` list of the metadata:
//! - `wayland` present: allowed. `x11` / `fallback-x11` are inert because the
//!   session has no X server, and the system override removes them anyway.
//! - `wayland` absent and `x11` or `fallback-x11` present: rejected, the
//!   application needs an X server.
//! - no display socket at all: allowed (command-line or headless tools).

use std::collections::BTreeSet;

const MAX_METADATA_BYTES: usize = 256 * 1024;

/// Why an application cannot run on a Wayland-only desktop.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FlatpakDisplayRejection {
    /// Requests `x11` and no `wayland`.
    RequiresX11,
    /// Requests only `fallback-x11` and no `wayland`.
    RequiresXWaylandFallback,
    /// The metadata is oversized or corrupt, so nothing can be vouched for.
    UnreadableMetadata,
}

/// Outcome of the display-server policy for one application.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FlatpakDisplayVerdict {
    Allowed,
    Rejected(FlatpakDisplayRejection),
}

impl FlatpakDisplayVerdict {
    /// Returns whether the application may be installed.
    pub const fn is_allowed(self) -> bool {
        matches!(self, Self::Allowed)
    }
}

fn granted_sockets(metadata: &str) -> Option<BTreeSet<String>> {
    if metadata.len() > MAX_METADATA_BYTES || metadata.contains('\0') {
        return None;
    }
    let mut in_context = false;
    let mut sockets = BTreeSet::new();
    for line in metadata.lines().map(str::trim) {
        if line.starts_with('[') && line.ends_with(']') {
            in_context = &line[1..line.len() - 1] == "Context";
            continue;
        }
        if !in_context {
            continue;
        }
        if let Some(("sockets", value)) = line.split_once('=').map(|(k, v)| (k.trim(), v)) {
            for socket in value.split(';').map(str::trim).filter(|s| !s.is_empty()) {
                match socket.strip_prefix('!') {
                    Some(denied) => {
                        sockets.remove(denied);
                    }
                    None => {
                        sockets.insert(socket.to_owned());
                    }
                }
            }
        }
    }
    Some(sockets)
}

/// Evaluates Flatpak metadata text. Unreadable or oversized metadata is
/// rejected rather than guessed at.
pub fn evaluate_flatpak_display_access(metadata: &str) -> FlatpakDisplayVerdict {
    let Some(sockets) = granted_sockets(metadata) else {
        return FlatpakDisplayVerdict::Rejected(FlatpakDisplayRejection::UnreadableMetadata);
    };
    if sockets.contains("wayland") {
        return FlatpakDisplayVerdict::Allowed;
    }
    if sockets.contains("x11") {
        FlatpakDisplayVerdict::Rejected(FlatpakDisplayRejection::RequiresX11)
    } else if sockets.contains("fallback-x11") {
        FlatpakDisplayVerdict::Rejected(FlatpakDisplayRejection::RequiresXWaylandFallback)
    } else {
        FlatpakDisplayVerdict::Allowed
    }
}

#[cfg(test)]
#[path = "../../tests/unit/linux/flatpak_display_policy_tests.rs"]
mod tests;
