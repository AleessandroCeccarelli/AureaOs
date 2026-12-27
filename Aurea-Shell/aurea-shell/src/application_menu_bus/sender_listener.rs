// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2026 Alessandro Ceccarelli

//! Dedicated blocking worker for D-Bus unique-sender owner-loss signals.

use std::sync::mpsc::{self, Receiver, SyncSender};
use std::thread::{self, JoinHandle};

use zbus::blocking::{Connection, MessageIterator};
use zbus::message::Type;
use zbus::MatchRule;

use super::sender_lifecycle::lost_unique_sender;

const DBUS_DAEMON: &str = "org.freedesktop.DBus";
const DBUS_PATH: &str = "/org/freedesktop/DBus";
const DBUS_INTERFACE: &str = "org.freedesktop.DBus";
const NAME_OWNER_CHANGED: &str = "NameOwnerChanged";
const MAX_QUEUED_SIGNALS: usize = 32;
const MAX_QUEUED_OWNER_LOSSES: usize = 256;

/// Owns the signal worker and its cancellation connection.
///
/// Dropping this value closes the shared zbus connection, which wakes the
/// blocking message iterator, then joins the worker before returning.
pub struct ApplicationMenuSenderListener {
    shutdown_connection: Option<Connection>,
    worker: Option<JoinHandle<()>>,
}

impl ApplicationMenuSenderListener {
    /// Starts listening and returns only after the D-Bus match rule is active.
    ///
    /// The caller owns the returned receiver and must remove each exact sender
    /// from its registry and invalidate that sender's menu/invocations.
    pub fn start(connection: Connection) -> Result<(Self, Receiver<String>), String> {
        let shutdown_connection = connection.clone();
        let (sender, receiver) = mpsc::sync_channel(MAX_QUEUED_OWNER_LOSSES);
        let (ready_sender, ready_receiver) = mpsc::sync_channel(1);

        let worker = thread::Builder::new()
            .name("aurea-menu-sender-lifecycle".to_owned())
            .spawn(move || {
                run(connection, sender, ready_sender);
            })
            .map_err(|error| format!("menu sender listener thread failed: {error}"))?;

        match ready_receiver.recv() {
            Ok(Ok(())) => Ok((
                Self {
                    shutdown_connection: Some(shutdown_connection),
                    worker: Some(worker),
                },
                receiver,
            )),
            Ok(Err(reason)) => {
                let _ = shutdown_connection.close();
                let _ = worker.join();
                Err(reason)
            }
            Err(_) => {
                let _ = shutdown_connection.close();
                let _ = worker.join();
                Err("menu sender listener exited before subscription".to_owned())
            }
        }
    }

    /// Stops the listener and waits for its worker to terminate.
    pub fn stop(mut self) -> Result<(), String> {
        self.close_connection();
        let worker = self.worker.take();
        match worker.map(JoinHandle::join) {
            Some(Ok(())) | None => Ok(()),
            Some(Err(_)) => Err("menu sender listener worker panicked".to_owned()),
        }
    }

    fn close_connection(&mut self) {
        if let Some(connection) = self.shutdown_connection.take() {
            let _ = connection.close();
        }
    }
}

impl Drop for ApplicationMenuSenderListener {
    fn drop(&mut self) {
        self.close_connection();
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

fn run(
    connection: Connection,
    sender: SyncSender<String>,
    ready: SyncSender<Result<(), String>>,
) {
    let rule = match owner_loss_rule() {
        Ok(rule) => rule,
        Err(error) => {
            let _ = ready.send(Err(format!("menu sender match rule invalid: {error}")));
            return;
        }
    };

    let messages = match MessageIterator::for_match_rule(
        rule,
        &connection,
        Some(MAX_QUEUED_SIGNALS),
    ) {
        Ok(messages) => messages,
        Err(error) => {
            let _ = ready.send(Err(format!("menu sender subscription failed: {error}")));
            return;
        }
    };

    if ready.send(Ok(())).is_err() {
        return;
    }

    for message in messages {
        let Ok(message) = message else {
            break;
        };
        if let Some(unique_sender) = lost_unique_sender(&message)
            && sender.try_send(unique_sender).is_err()
        {
            // A full queue is a fail-closed condition: the owner observes
            // receiver disconnection and must discard the entire registry.
            break;
        }
    }
}

fn owner_loss_rule() -> Result<MatchRule<'static>, zbus::Error> {
    Ok(MatchRule::builder()
        .msg_type(Type::Signal)
        .sender(DBUS_DAEMON)?
        .path(DBUS_PATH)?
        .interface(DBUS_INTERFACE)?
        .member(NAME_OWNER_CHANGED)?
        .build())
}
