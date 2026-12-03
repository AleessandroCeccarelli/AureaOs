// SPDX-License-Identifier: GPL-3.0-or-later
//! Fedora/systemd-logind implementation of the platform power backend.
//!
//! This adapter uses the system D-Bus API directly through zbus. It never
//! invokes systemctl or a shell. Call it from a worker thread: D-Bus method
//! calls are synchronous and must not block a Wayland/calloop event loop.

use crate::{PowerAction, PowerBackend, PowerManagerError, Result};
use zbus::blocking::{Connection, Proxy};

const LOGIND_DESTINATION: &str = "org.freedesktop.login1";
const LOGIND_PATH: &str = "/org/freedesktop/login1";
const LOGIND_INTERFACE: &str = "org.freedesktop.login1.Manager";

/// Power backend connected to the host's system D-Bus and systemd-logind.
pub struct LogindBackend {
    connection: Connection,
}

impl LogindBackend {
    /// Opens a connection to the system bus.
    ///
    /// The caller must run this from a service/worker context, not from the
    /// compositor's event loop.
    pub fn connect_system_bus() -> Result<Self> {
        let connection = Connection::system()
            .map_err(|_| PowerManagerError::PlatformConnectionUnavailable)?;
        Ok(Self { connection })
    }

    fn method_for(action: PowerAction) -> &'static str {
        match action {
            PowerAction::Shutdown => "PowerOff",
            PowerAction::Restart => "Reboot",
            PowerAction::Suspend => "Suspend",
        }
    }
}

impl PowerBackend for LogindBackend {
    fn execute(&self, action: PowerAction) -> Result<()> {
        let proxy = Proxy::new(
            &self.connection,
            LOGIND_DESTINATION,
            LOGIND_PATH,
            LOGIND_INTERFACE,
        )
        .map_err(|_| PowerManagerError::PlatformConnectionUnavailable)?;

        // The boolean requests interactive authorization from logind/Polkit.
        // AureaOS does not grant itself privileges or bypass system policy.
        let _: () = proxy
            .call(Self::method_for(action), &(true,))
            .map_err(|_| PowerManagerError::BackendRejected)?;

        Ok(())
    }

    fn identifier(&self) -> &'static str {
        "systemd-logind"
    }
}

#[cfg(test)]
mod tests {
    use super::LogindBackend;
    use crate::PowerAction;

    #[test]
    fn actions_map_only_to_documented_logind_methods() {
        assert_eq!(LogindBackend::method_for(PowerAction::Shutdown), "PowerOff");
        assert_eq!(LogindBackend::method_for(PowerAction::Restart), "Reboot");
        assert_eq!(LogindBackend::method_for(PowerAction::Suspend), "Suspend");
    }
}
