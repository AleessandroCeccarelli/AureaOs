// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — D-Bus session peer credentials
// Copyright (C) 2026 Alessandro Ceccarelli

//! Obtains peer UID/PID from the D-Bus daemon for a unique session-bus sender.
//!
//! This adapter is transport infrastructure for trusted AureaOS services. It
//! must run on a service worker, not a compositor or UI event loop. It does
//! not resolve an application identity or authorize a capability.

use std::sync::Arc;

use aurea_desktop_api::application::{
    BusCredentialProvider, BusPeerCredentials, IdentityResolutionError, MAX_BUS_SENDER_BYTES,
};
use zbus::blocking::{Connection, Proxy};

const DBUS_DESTINATION: &str = "org.freedesktop.DBus";
const DBUS_PATH: &str = "/org/freedesktop/DBus";
const DBUS_INTERFACE: &str = "org.freedesktop.DBus";

/// Queries the session-bus daemon for kernel-authenticated peer credentials.
pub struct SessionBusCredentialProvider {
    connection: Arc<Connection>,
}

impl SessionBusCredentialProvider {
    /// Connects to the user session bus.
    ///
    /// The connection belongs to the trusted service. Do not construct this
    /// adapter in an application and do not accept a bus address from a client.
    pub fn connect() -> Result<Self, SessionBusCredentialProviderError> {
        let connection = Connection::session()
            .map_err(|_| SessionBusCredentialProviderError::SessionBusUnavailable)?;
        Ok(Self {
            connection: Arc::new(connection),
        })
    }

    fn query_credentials(
        &self,
        unique_sender: &str,
    ) -> Result<BusPeerCredentials, IdentityResolutionError> {
        if !is_valid_unique_sender(unique_sender) {
            return Err(IdentityResolutionError::InvalidBusSender);
        }

        let proxy = Proxy::new(
            self.connection.as_ref(),
            DBUS_DESTINATION,
            DBUS_PATH,
            DBUS_INTERFACE,
        )
        .map_err(|_| IdentityResolutionError::PeerUnavailable)?;

        // These values come from the bus daemon, never from method arguments
        // supplied by the remote application.
        let user_id: u32 = proxy
            .call("GetConnectionUnixUser", &(unique_sender))
            .map_err(|_| IdentityResolutionError::CredentialsUnavailable)?;
        let process_id: u32 = proxy
            .call("GetConnectionUnixProcessID", &(unique_sender))
            .map_err(|_| IdentityResolutionError::CredentialsUnavailable)?;

        if process_id == 0 {
            return Err(IdentityResolutionError::ProcessExited);
        }

        Ok(BusPeerCredentials {
            user_id,
            process_id,
        })
    }
}

impl BusCredentialProvider for SessionBusCredentialProvider {
    fn credentials_for_sender(
        &self,
        unique_sender: &str,
    ) -> Result<BusPeerCredentials, IdentityResolutionError> {
        self.query_credentials(unique_sender)
    }
}

fn is_valid_unique_sender(sender: &str) -> bool {
    sender.len() <= MAX_BUS_SENDER_BYTES
        && sender.starts_with(':')
        && sender.len() > 1
        && sender[1..].split('.').all(|part| {
            !part.is_empty()
                && part
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_')
        })
}

/// Failure to establish the trusted user session-bus connection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionBusCredentialProviderError {
    SessionBusUnavailable,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_only_unique_bus_names() {
        assert!(is_valid_unique_sender(":1.42"));
        assert!(is_valid_unique_sender(":a_b-2.7"));
        assert!(!is_valid_unique_sender("org.example.App"));
        assert!(!is_valid_unique_sender(":"));
        assert!(!is_valid_unique_sender(":1..2"));
        assert!(!is_valid_unique_sender(":1.2/Path"));
        assert!(!is_valid_unique_sender(&format!(
            ":{}",
            "a".repeat(MAX_BUS_SENDER_BYTES)
        )));
    }
}
