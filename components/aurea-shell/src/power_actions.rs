// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Executes explicit desktop power actions through systemd-logind via systemctl.

use std::io;
use std::process::Command;

use aurea_desktop_api::desktop_interaction::PowerAction;

/// Requests a system power transition without blocking the shell event loop.
///
/// systemctl forwards the request to systemd-logind, which applies the active
/// session's authorization policy. No shell is involved and no command string
/// is interpolated.
pub(crate) fn request(action: PowerAction) -> io::Result<()> {
    let status = Command::new("systemctl")
        .args(["--no-block", action.systemctl_verb()])
        .status()?;

    if status.success() {
        Ok(())
    } else {
        Err(io::Error::other(format!(
            "systemctl {} returned {status}",
            action.systemctl_verb()
        )))
    }
}

#[cfg(test)]
mod tests {
    use aurea_desktop_api::desktop_interaction::PowerAction;

    #[test]
    fn power_actions_map_to_explicit_systemd_operations() {
        assert_eq!(PowerAction::Shutdown.systemctl_verb(), "poweroff");
        assert_eq!(PowerAction::Restart.systemctl_verb(), "reboot");
        assert_eq!(PowerAction::Suspend.systemctl_verb(), "suspend");
    }
}
