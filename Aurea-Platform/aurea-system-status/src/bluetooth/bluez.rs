// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Read-only BlueZ availability monitor.
//!
//! This first adapter reports whether the system BlueZ service owns its bus
//! name. It deliberately does not claim that an adapter is powered, discoverable
//! or paired; those states require ObjectManager device enumeration.

use std::{
    sync::{Arc, atomic::{AtomicBool, Ordering}, mpsc::{self, Receiver, Sender}},
    thread::{self, JoinHandle},
    time::Duration,
};
use zbus::blocking::{fdo::ObjectManagerProxy, Connection, Proxy};

const BLUEZ_NAME: &str = "org.bluez";
const DBUS_NAME: &str = "org.freedesktop.DBus";
const DBUS_PATH: &str = "/org/freedesktop/DBus";
const DBUS_INTERFACE: &str = "org.freedesktop.DBus";
const POLL_INTERVAL: Duration = Duration::from_secs(5);


const ADAPTER_INTERFACE: &str = "org.bluez.Adapter1";
const DEVICE_INTERFACE: &str = "org.bluez.Device1";

/// A BlueZ adapter discovered through ObjectManager.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BluetoothAdapter {
    pub object_path: String,
    pub name: Option<String>,
    pub powered: bool,
    pub discoverable: bool,
    pub discovering: bool,
}

/// A Bluetooth peer known to BlueZ. Address is intentionally not exposed;
/// the stable D-Bus object path is used as the session-local identifier.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BluetoothDevice {
    pub object_path: String,
    pub name: Option<String>,
    pub paired: bool,
    pub connected: bool,
    pub trusted: bool,
}

/// Read-only inventory returned by BlueZ ObjectManager.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BluetoothInventory {
    pub adapters: Vec<BluetoothAdapter>,
    pub devices: Vec<BluetoothDevice>,
}

impl BluetoothInventory {
    pub fn service_available(&self) -> bool {
        true
    }

    pub fn powered_adapter_count(&self) -> usize {
        self.adapters.iter().filter(|adapter| adapter.powered).count()
    }

    pub fn connected_device_count(&self) -> usize {
        self.devices.iter().filter(|device| device.connected).count()
    }
}

/// Reads the current adapter and device inventory from BlueZ. This operation
/// is intended for the provider worker, never for the compositor or Shell UI.
pub fn read_bluetooth_inventory() -> zbus::Result<BluetoothInventory> {
    let connection = Connection::system()?;
    let manager = ObjectManagerProxy::new(&connection, BLUEZ_NAME, "/")?;
    let objects = manager.get_managed_objects()?;
    let mut inventory = BluetoothInventory::default();

    for (path, interfaces) in objects {
        if let Some(properties) = interfaces.iter().find(|(name, _)| name.as_str() == ADAPTER_INTERFACE).map(|(_, properties)| properties) {
            inventory.adapters.push(BluetoothAdapter {
                object_path: path.to_string(),
                name: property_string(properties, "Alias").or_else(|| property_string(properties, "Name")),
                powered: property_bool(properties, "Powered").unwrap_or(false),
                discoverable: property_bool(properties, "Discoverable").unwrap_or(false),
                discovering: property_bool(properties, "Discovering").unwrap_or(false),
            });
        }
        if let Some(properties) = interfaces.iter().find(|(name, _)| name.as_str() == DEVICE_INTERFACE).map(|(_, properties)| properties) {
            inventory.devices.push(BluetoothDevice {
                object_path: path.to_string(),
                name: property_string(properties, "Alias").or_else(|| property_string(properties, "Name")),
                paired: property_bool(properties, "Paired").unwrap_or(false),
                connected: property_bool(properties, "Connected").unwrap_or(false),
                trusted: property_bool(properties, "Trusted").unwrap_or(false),
            });
        }
    }

    inventory.adapters.sort_by(|left, right| left.object_path.cmp(&right.object_path));
    inventory.devices.sort_by(|left, right| left.name.cmp(&right.name).then_with(|| left.object_path.cmp(&right.object_path)));
    Ok(inventory)
}


/// Explicit BlueZ control boundary.
///
/// These methods perform blocking D-Bus calls. Invoke them from a dedicated
/// service worker, never from the Shell event loop or compositor thread.
#[derive(Debug, Clone, Copy, Default)]
pub struct BluetoothController;

impl BluetoothController {
    /// Changes adapter radio power. BlueZ may reject this when rfkill blocks it.
    pub fn set_powered(&self, adapter_path: &str, powered: bool) -> zbus::Result<()> {
        let proxy = adapter_proxy(adapter_path)?;
        proxy.set_property("Powered", powered)
    }

    /// Starts discovery on the selected adapter.
    pub fn start_discovery(&self, adapter_path: &str) -> zbus::Result<()> {
        adapter_proxy(adapter_path)?.call::<_, _, ()>("StartDiscovery", &())
    }

    /// Stops discovery on the selected adapter.
    pub fn stop_discovery(&self, adapter_path: &str) -> zbus::Result<()> {
        adapter_proxy(adapter_path)?.call::<_, _, ()>("StopDiscovery", &())
    }

    /// Connects a known BlueZ device object.
    pub fn connect_device(&self, device_path: &str) -> zbus::Result<()> {
        device_proxy(device_path)?.call::<_, _, ()>("Connect", &())
    }

    /// Disconnects a connected BlueZ device object.
    pub fn disconnect_device(&self, device_path: &str) -> zbus::Result<()> {
        device_proxy(device_path)?.call::<_, _, ()>("Disconnect", &())
    }

    /// Removes a device and its stored pairing from the selected adapter.
    pub fn remove_device(&self, adapter_path: &str, device_path: &str) -> zbus::Result<()> {
        let device_path = zbus::zvariant::OwnedObjectPath::try_from(device_path.to_owned())
            .map_err(|error| zbus::Error::Failure(error.to_string()))?;
        adapter_proxy(adapter_path)?.call::<_, _, ()>("RemoveDevice", &(device_path,))
    }
}

fn adapter_proxy(path: &str) -> zbus::Result<Proxy<'static>> {
    let connection = Connection::system()?;
    Proxy::new_owned(connection, BLUEZ_NAME, path.to_owned(), ADAPTER_INTERFACE)
}

fn device_proxy(path: &str) -> zbus::Result<Proxy<'static>> {
    let connection = Connection::system()?;
    Proxy::new_owned(connection, BLUEZ_NAME, path.to_owned(), DEVICE_INTERFACE)
}

/// Periodically publishes the latest BlueZ adapter/device inventory.
pub struct BluetoothInventoryMonitor {
    receiver: Receiver<BluetoothInventory>,
    stop: Arc<AtomicBool>,
    worker: Option<JoinHandle<()>>,
}

impl BluetoothInventoryMonitor {
    /// Starts inventory polling on a dedicated worker.
    pub fn start() -> std::io::Result<Self> {
        let (sender, receiver) = mpsc::sync_channel(1);
        let stop = Arc::new(AtomicBool::new(false));
        let worker_stop = Arc::clone(&stop);
        let worker = thread::Builder::new()
            .name("aurea-bluetooth-inventory".into())
            .spawn(move || {
                let mut previous: Option<BluetoothInventory> = None;
                while !worker_stop.load(Ordering::Acquire) {
                    if let Ok(inventory) = read_bluetooth_inventory() {
                        if previous.as_ref() != Some(&inventory) {
                            match sender.try_send(inventory.clone()) {
                                Ok(()) => previous = Some(inventory),
                                Err(mpsc::TrySendError::Full(_)) => previous = None,
                                Err(mpsc::TrySendError::Disconnected(_)) => return,
                            }
                        }
                    } else {
                        previous = None;
                    }
                    let mut elapsed = Duration::ZERO;
                    while elapsed < POLL_INTERVAL && !worker_stop.load(Ordering::Acquire) {
                        thread::sleep(Duration::from_millis(100));
                        elapsed += Duration::from_millis(100);
                    }
                }
            })?;
        Ok(Self { receiver, stop, worker: Some(worker) })
    }

    /// Returns the newest complete inventory without blocking the Shell loop.
    pub fn try_recv(&self) -> Result<BluetoothInventory, mpsc::TryRecvError> {
        self.receiver.try_recv()
    }
}

impl Drop for BluetoothInventoryMonitor {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        drop(self.worker.take());
    }
}

fn property_bool(
    properties: &std::collections::HashMap<String, zbus::zvariant::OwnedValue>,
    key: &str,
) -> Option<bool> {
    properties.get(key).and_then(|value| bool::try_from(value.clone()).ok())
}

fn property_string(
    properties: &std::collections::HashMap<String, zbus::zvariant::OwnedValue>,
    key: &str,
) -> Option<String> {
    properties.get(key).and_then(|value| String::try_from(value.clone()).ok())
}

/// Availability of the BlueZ system service, not an adapter power state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BluetoothServiceStatus {
    /// The BlueZ service currently owns its well-known system-bus name.
    Available,
    /// The service is not currently present or the system bus is unavailable.
    #[default]
    Unavailable,
}

/// Owns the read-only BlueZ availability worker.
pub struct BluetoothServiceMonitor {
    receiver: Receiver<BluetoothServiceStatus>,
    stop: Arc<AtomicBool>,
    worker: Option<JoinHandle<()>>,
}

impl BluetoothServiceMonitor {
    /// Starts monitoring without making desktop startup depend on BlueZ.
    pub fn start() -> std::io::Result<Self> {
        let (sender, receiver) = mpsc::sync_channel(1);
        let stop = Arc::new(AtomicBool::new(false));
        let worker_stop = Arc::clone(&stop);
        let worker = thread::Builder::new()
            .name("aurea-bluetooth-status".into())
            .spawn(move || run_monitor(sender, worker_stop))?;
        Ok(Self { receiver, stop, worker: Some(worker) })
    }

    /// Reads the newest service availability without blocking the Shell loop.
    pub fn try_recv(&self) -> Result<BluetoothServiceStatus, mpsc::TryRecvError> {
        self.receiver.try_recv()
    }
}

impl Drop for BluetoothServiceMonitor {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        drop(self.worker.take());
    }
}

fn run_monitor(sender: Sender<BluetoothServiceStatus>, stop: Arc<AtomicBool>) {
    let mut previous = None;
    while !stop.load(Ordering::Acquire) {
        let status = read_status().unwrap_or_default();
        if previous != Some(status) {
            match sender.try_send(status) {
                Ok(()) => previous = Some(status),
                Err(mpsc::TrySendError::Full(_)) => previous = None,
                Err(mpsc::TrySendError::Disconnected(_)) => return,
            }
        }
        let mut elapsed = Duration::ZERO;
        while elapsed < POLL_INTERVAL && !stop.load(Ordering::Acquire) {
            thread::sleep(Duration::from_millis(100));
            elapsed += Duration::from_millis(100);
        }
    }
}

fn read_status() -> zbus::Result<BluetoothServiceStatus> {
    let connection = Connection::system()?;
    let dbus = Proxy::new(&connection, DBUS_NAME, DBUS_PATH, DBUS_INTERFACE)?;
    let owner: bool = dbus.call("NameHasOwner", &(BLUEZ_NAME,))?;
    Ok(if owner { BluetoothServiceStatus::Available } else { BluetoothServiceStatus::Unavailable })
}
