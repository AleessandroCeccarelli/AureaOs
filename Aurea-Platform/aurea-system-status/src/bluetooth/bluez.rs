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
use zbus::blocking::{Connection, Proxy};

const BLUEZ_NAME: &str = "org.bluez";
const DBUS_NAME: &str = "org.freedesktop.DBus";
const DBUS_PATH: &str = "/org/freedesktop/DBus";
const DBUS_INTERFACE: &str = "org.freedesktop.DBus";
const POLL_INTERVAL: Duration = Duration::from_secs(5);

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
