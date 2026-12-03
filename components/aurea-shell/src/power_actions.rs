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
pub(crate) fn request(_action: PowerAction) -> io::Result<()> {
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        "AureaOS Power Management service is not available; no power action was executed",
    ))
}

#[cfg(test)]
mod tests {
    use super::request;
    use aurea_desktop_api::desktop_interaction::PowerAction;

    #[test]
    fn power_actions_are_not_executed_before_the_service_is_available() {
        for action in [
            PowerAction::Shutdown,
            PowerAction::Restart,
            PowerAction::Suspend,
        ] {
            let error = request(action).expect_err("power action must remain unavailable");
            assert_eq!(error.kind(), std::io::ErrorKind::Unsupported);
            assert!(error.to_string().contains("no power action was executed"));
        }
    }
}
