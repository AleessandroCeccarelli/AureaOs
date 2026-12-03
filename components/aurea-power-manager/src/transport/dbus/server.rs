// SPDX-License-Identifier: GPL-3.0-or-later
//! D-Bus session-service lifecycle and well-known-name registration.

use crate::{LogindBackend, PowerManagerConfig, PowerRequestSnapshot};
use std::sync::mpsc::{self, Receiver};
use std::thread;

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

/// Starts Power1 inside the desktop process and returns its private Shell capability
/// together with the request inbox. The D-Bus server owns its background thread.
pub fn start_in_process() -> Result<
    (
        super::ShellConfirmationHandle<LogindBackend>,
        Receiver<PowerRequestSnapshot>,
    ),
    String,
> {
    let (ready_sender, ready_receiver) = mpsc::sync_channel(1);
    thread::Builder::new()
        .name("aurea-power-dbus".into())
        .spawn(move || {
            let startup = (|| {
                let backend =
                    LogindBackend::connect_system_bus().map_err(|error| error.to_string())?;
                let connection = zbus::block_on(zbus::Connection::session())
                    .map_err(|error| error.to_string())?;
                let (notification_sender, notification_receiver) = mpsc::channel();
                let (interface, shell_handle) = super::PowerDbusInterface::with_shell_inbox(
                    backend,
                    PowerManagerConfig::default(),
                    notification_sender,
                );
                zbus::block_on(async {
                    connection
                        .object_server()
                        .at(OBJECT_PATH, interface)
                        .await?;
                    connection.request_name(BUS_NAME).await
                })
                .map_err(|error| error.to_string())?;
                Ok((shell_handle, notification_receiver, connection))
            })();
            match startup {
                Ok((handle, receiver, connection)) => {
                    let _connection = connection;
                    if ready_sender.send(Ok((handle, receiver))).is_ok() {
                        let _ = zbus::block_on(std::future::pending::<()>());
                    }
                }
                Err(error) => {
                    let _ = ready_sender.send(Err(error));
                }
            }
        })
        .map_err(|error| format!("Unable to start Power1 thread: {error}"))?;
    ready_receiver
        .recv()
        .map_err(|_| "Power1 thread stopped during startup".to_string())?
}
