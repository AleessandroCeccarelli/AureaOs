// SPDX-License-Identifier: GPL-3.0-or-later
//! D-Bus session-service lifecycle and well-known-name registration.

use crate::{LogindBackend, PowerManagerConfig};

use super::PowerDbusInterface;

const BUS_NAME: &str = "org.aureaos.Power1";
const OBJECT_PATH: &str = "/org/aureaos/Power1";

/// Run the public Power1 service until the process is stopped.
///
/// The interface deliberately rejects every confirmation until a trusted
/// Shell authentication channel is implemented. Connecting the logind backend
/// here does not make it callable by D-Bus clients.
pub fn run() -> zbus::Result<()> {
    zbus::block_on(async {
        let backend = LogindBackend::connect_system_bus()
            .map_err(|error| zbus::Error::Failure(error.to_string()))?;
        let connection = zbus::Connection::session().await?;

        connection
            .object_server()
            .at(
                OBJECT_PATH,
                PowerDbusInterface::new(backend, PowerManagerConfig::default()),
            )
            .await?;

        connection.request_name(BUS_NAME).await?;

        // Keep the connection and exported object alive for the process lifetime.
        std::future::pending::<()>().await;
        Ok(())
    })
}
