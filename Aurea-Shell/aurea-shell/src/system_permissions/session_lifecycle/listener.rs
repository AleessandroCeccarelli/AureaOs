// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2027 Alessandro Ceccarelli

//! Bounded, owner-thread-independent subscription to logind SessionRemoved.

use std::{
    sync::mpsc::{self, Receiver, SyncSender},
    thread::{self, JoinHandle},
};

use zbus::{
    MatchRule,
    blocking::{Connection, MessageIterator},
    message::Type,
};

const LOGIND_NAME: &str = "org.freedesktop.login1";
const LOGIND_PATH: &str = "/org/freedesktop/login1";
const LOGIND_INTERFACE: &str = "org.freedesktop.login1.Manager";
const SIGNAL_QUEUE_CAPACITY: usize = 8;

/// Owns the system-bus subscription and its cancellation connection.
///
/// The match is installed before start returns. Dropping the listener closes
/// the shared connection, wakes the blocking iterator and joins its worker.
pub(super) struct SessionRemovedListener {
    shutdown_connection: Option<Connection>,
    worker: Option<JoinHandle<()>>,
}

impl SessionRemovedListener {
    /// Subscribes to the authoritative logind session-removal signal.
    pub(super) fn start(
        expected_session_id: &str,
    ) -> Result<(Self, Receiver<String>), String> {
        if expected_session_id.is_empty()
            || expected_session_id.len() > 128
            || expected_session_id.chars().any(char::is_control)
        {
            return Err("verified logind session identifier is invalid".to_owned());
        }

        let connection = Connection::system()
            .map_err(|error| format!("logind system bus unavailable: {error}"))?;
        let shutdown_connection = connection.clone();
        let (sender, receiver) = mpsc::sync_channel(SIGNAL_QUEUE_CAPACITY);
        let (ready_sender, ready_receiver) = mpsc::sync_channel(1);
        let expected_session_id = expected_session_id.to_owned();

        let worker = thread::Builder::new()
            .name("aurea-logind-session-lifecycle".to_owned())
            .spawn(move || run(connection, expected_session_id, sender, ready_sender))
            .map_err(|error| format!("logind session listener thread failed: {error}"))?;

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
                Err("logind session listener exited before subscription".to_owned())
            }
        }
    }

    fn close_connection(&mut self) {
        if let Some(connection) = self.shutdown_connection.take() {
            let _ = connection.close();
        }
    }
}

impl Drop for SessionRemovedListener {
    fn drop(&mut self) {
        self.close_connection();
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

fn run(
    connection: Connection,
    expected_session_id: String,
    sender: SyncSender<String>,
    ready: SyncSender<Result<(), String>>,
) {
    let rule = match MatchRule::builder()
        .msg_type(Type::Signal)
        .sender(LOGIND_NAME)
        .and_then(|rule| rule.path(LOGIND_PATH))
        .and_then(|rule| rule.interface(LOGIND_INTERFACE))
        .and_then(|rule| rule.member("SessionRemoved"))
    {
        Ok(rule) => rule.build(),
        Err(error) => {
            let _ = ready.send(Err(format!("logind SessionRemoved match rule invalid: {error}")));
            return;
        }
    };

    let messages = match MessageIterator::for_match_rule(rule, &connection, Some(SIGNAL_QUEUE_CAPACITY)) {
        Ok(messages) => messages,
        Err(error) => {
            let _ = ready.send(Err(format!("logind SessionRemoved subscription failed: {error}")));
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
        let Ok((session_id, _object_path)) = message.body().deserialize::<(String, zbus::zvariant::OwnedObjectPath)>() else {
            continue;
        };
        if session_id != expected_session_id {
            continue;
        }
        match sender.try_send(session_id) {
            Ok(()) => {}
            Err(mpsc::TrySendError::Full(_)) => break,
            Err(mpsc::TrySendError::Disconnected(_)) => return,
        }
    }
}
