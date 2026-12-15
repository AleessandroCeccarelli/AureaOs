// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! BlueZ Agent1 D-Bus adapter.
//!
//! The interface is hosted on a dedicated worker. Interactive callbacks wait
//! only on the bounded pairing broker and always fail closed on timeout,
//! cancellation or an unavailable Settings consumer.

use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread::{self, JoinHandle},
    time::Duration,
};

use zbus::{
    DBusError,
    blocking::{Connection, Proxy},
    zvariant::OwnedObjectPath,
};

use super::{
    pairing::{PairingAgentClient, PairingDecision, PairingPromptKind, PairingRequestError},
    service_permissions::{BluetoothServicePermission, BluetoothServicePermissionController},
};

const BLUEZ_NAME: &str = "org.bluez";
const DBUS_NAME: &str = "org.freedesktop.DBus";
const DBUS_PATH: &str = "/org/freedesktop/DBus";
const DBUS_INTERFACE: &str = "org.freedesktop.DBus";
const AGENT_MANAGER_PATH: &str = "/org/bluez";
const AGENT_MANAGER_INTERFACE: &str = "org.bluez.AgentManager1";
const AGENT_PATH: &str = "/org/aureaos/Bluetooth/Agent";
// The native system credential surface provides trusted keyboard entry and
// can display comparison codes. Advertise the full input/output capability.
const AGENT_CAPABILITY: &str = "KeyboardDisplay";

#[derive(Debug, DBusError)]
#[zbus(prefix = "org.bluez.Error")]
enum BluezAgentError {
    Rejected(String),
    Canceled(String),
    // Part of the org.bluez.Error set; no code path produces it yet.
    #[allow(dead_code)]
    AuthenticationRejected(String),
    Failed(String),
}

impl From<PairingRequestError> for BluezAgentError {
    fn from(error: PairingRequestError) -> Self {
        match error {
            PairingRequestError::TimedOut => Self::Canceled("User confirmation timed out".into()),
            PairingRequestError::Cancelled | PairingRequestError::StaleRequest => {
                Self::Canceled("Pairing request was cancelled".into())
            }
            PairingRequestError::InvalidDecision | PairingRequestError::InvalidPrompt => {
                Self::Rejected("The pairing decision is invalid".into())
            }
            PairingRequestError::Busy | PairingRequestError::Unavailable => {
                Self::Failed("AureaOS Settings is unavailable".into())
            }
        }
    }
}

struct BluezAgent {
    client: PairingAgentClient,
    service_permissions: BluetoothServicePermissionController,
}

impl BluezAgent {
    fn request(
        &self,
        device: &OwnedObjectPath,
        kind: PairingPromptKind,
    ) -> Result<PairingDecision, BluezAgentError> {
        self.client
            .request_decision(device.to_string(), kind)
            .map_err(BluezAgentError::from)
    }

    fn accepted(
        &self,
        device: &OwnedObjectPath,
        kind: PairingPromptKind,
    ) -> Result<(), BluezAgentError> {
        match self.request(device, kind)? {
            PairingDecision::Accept => Ok(()),
            PairingDecision::Reject | PairingDecision::Cancel => Err(BluezAgentError::Rejected(
                "The user rejected this request".into(),
            )),
            _ => Err(BluezAgentError::Rejected(
                "The response did not match the request".into(),
            )),
        }
    }
}

#[zbus::interface(name = "org.bluez.Agent1")]
impl BluezAgent {
    /// BlueZ calls this when the agent is being released.
    fn release(&self) {
        self.client.cancel_all_pending();
    }

    fn request_pin_code(&self, device: OwnedObjectPath) -> Result<String, BluezAgentError> {
        match self.request(&device, PairingPromptKind::RequestPinCode)? {
            PairingDecision::ProvidePinCode(pin) => Ok(pin.into_inner()),
            PairingDecision::Reject | PairingDecision::Cancel => {
                Err(BluezAgentError::Rejected("PIN entry was rejected".into()))
            }
            _ => Err(BluezAgentError::Rejected("Invalid PIN response".into())),
        }
    }

    fn display_pin_code(
        &self,
        device: OwnedObjectPath,
        pin_code: String,
    ) -> Result<(), BluezAgentError> {
        self.client
            .notify(
                device.to_string(),
                PairingPromptKind::DisplayPinCode { pin_code },
            )
            .map(|_| ())
            .map_err(BluezAgentError::from)
    }

    fn request_passkey(&self, device: OwnedObjectPath) -> Result<u32, BluezAgentError> {
        match self.request(&device, PairingPromptKind::RequestPasskey)? {
            PairingDecision::ProvidePasskey(passkey) => {
                let value = passkey
                    .numeric_value()
                    .ok_or_else(|| BluezAgentError::Rejected("Invalid passkey response".into()))?;
                if value <= 999_999 {
                    Ok(value)
                } else {
                    Err(BluezAgentError::Rejected("Invalid passkey response".into()))
                }
            }
            PairingDecision::Reject | PairingDecision::Cancel => Err(BluezAgentError::Rejected(
                "Passkey entry was rejected".into(),
            )),
            _ => Err(BluezAgentError::Rejected("Invalid passkey response".into())),
        }
    }

    fn display_passkey(
        &self,
        device: OwnedObjectPath,
        passkey: u32,
        entered: u16,
    ) -> Result<(), BluezAgentError> {
        if passkey > 999_999 {
            return Err(BluezAgentError::Rejected(
                "BlueZ supplied an invalid passkey".into(),
            ));
        }
        self.client
            .notify(
                device.to_string(),
                PairingPromptKind::DisplayPasskey { passkey, entered },
            )
            .map(|_| ())
            .map_err(BluezAgentError::from)
    }

    fn request_confirmation(
        &self,
        device: OwnedObjectPath,
        passkey: u32,
    ) -> Result<(), BluezAgentError> {
        if passkey > 999_999 {
            return Err(BluezAgentError::Rejected(
                "BlueZ supplied an invalid passkey".into(),
            ));
        }
        self.accepted(&device, PairingPromptKind::ConfirmPasskey { passkey })
    }

    fn request_authorization(&self, device: OwnedObjectPath) -> Result<(), BluezAgentError> {
        self.accepted(&device, PairingPromptKind::AuthorizePairing)
    }

    fn authorize_service(
        &self,
        device: OwnedObjectPath,
        uuid: String,
    ) -> Result<(), BluezAgentError> {
        match self
            .service_permissions
            .permission(&device.to_string(), &uuid)
        {
            BluetoothServicePermission::Allow => Ok(()),
            BluetoothServicePermission::Block => Err(BluezAgentError::Rejected(
                "AureaOS Settings blocks access to this Bluetooth service".into(),
            )),
            BluetoothServicePermission::Ask => {
                self.accepted(&device, PairingPromptKind::AuthorizeService { uuid })
            }
        }
    }

    fn cancel(&self) {
        self.client.cancel_all_pending();
    }
}

/// Owns the registered default BlueZ pairing agent.
pub struct BluetoothPairingAgentService {
    stop: Arc<AtomicBool>,
    worker: Option<JoinHandle<()>>,
}

impl BluetoothPairingAgentService {
    /// Starts Agent1 registration and owns its D-Bus connection on a worker.
    pub fn start(
        client: PairingAgentClient,
        service_permissions: BluetoothServicePermissionController,
    ) -> std::io::Result<Self> {
        let stop = Arc::new(AtomicBool::new(false));
        let worker_stop = Arc::clone(&stop);
        let worker = thread::Builder::new()
            .name("aurea-bluez-agent1".into())
            .spawn(move || {
                while !worker_stop.load(Ordering::Acquire) {
                    match run_agent(
                        client.clone(),
                        service_permissions.clone(),
                        Arc::clone(&worker_stop),
                    ) {
                        Ok(()) => break,
                        Err(error) => {
                            eprintln!("AureaOS: BlueZ Agent1 unavailable; retrying: {error}");
                            // Keep shutdown responsive while backing off. A
                            // single long sleep would leave a detached worker
                            // alive for the entire retry interval.
                            for _ in 0..30 {
                                if worker_stop.load(Ordering::Acquire) {
                                    break;
                                }
                                thread::sleep(Duration::from_millis(100));
                            }
                        }
                    }
                }
            })?;
        Ok(Self {
            stop,
            worker: Some(worker),
        })
    }
}

impl Drop for BluetoothPairingAgentService {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        drop(self.worker.take());
    }
}

fn run_agent(
    client: PairingAgentClient,
    service_permissions: BluetoothServicePermissionController,
    stop: Arc<AtomicBool>,
) -> zbus::Result<()> {
    let connection = Connection::system()?;
    connection.object_server().at(
        AGENT_PATH,
        BluezAgent {
            client,
            service_permissions,
        },
    )?;

    let manager = Proxy::new(
        &connection,
        BLUEZ_NAME,
        AGENT_MANAGER_PATH,
        AGENT_MANAGER_INTERFACE,
    )?;
    manager.call::<_, _, ()>("RegisterAgent", &(AGENT_PATH, AGENT_CAPABILITY))?;
    if let Err(error) = manager.call::<_, _, ()>("RequestDefaultAgent", &(AGENT_PATH,)) {
        let _ = manager.call::<_, _, ()>("UnregisterAgent", &(AGENT_PATH,));
        return Err(error);
    }

    // A system-bus connection can remain alive after bluetoothd exits. In
    // that case AgentManager1 has forgotten our registration even though the
    // local D-Bus connection still looks healthy. Verify BlueZ ownership and
    // re-register through the outer retry loop when the daemon disappears.
    let bus = Proxy::new(&connection, DBUS_NAME, DBUS_PATH, DBUS_INTERFACE)?;
    let mut next_owner_check = std::time::Instant::now();

    while !stop.load(Ordering::Acquire) {
        if std::time::Instant::now() >= next_owner_check {
            let owner = bus.call::<_, _, String>("GetNameOwner", &(BLUEZ_NAME,));
            if let Err(error) = owner {
                let _ = manager.call::<_, _, ()>("UnregisterAgent", &(AGENT_PATH,));
                return Err(error);
            }
            next_owner_check = std::time::Instant::now() + Duration::from_secs(2);
        }
        thread::sleep(Duration::from_millis(100));
    }

    let _ = manager.call::<_, _, ()>("UnregisterAgent", &(AGENT_PATH,));
    Ok(())
}
