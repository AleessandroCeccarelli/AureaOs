// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2027 Alessandro Ceccarelli

//! Reconnecting, bounded subscription to logind SessionRemoved.

use std::{
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, SyncSender},
    },
    thread::{self, JoinHandle},
    time::Duration,
};

use zbus::{
    MatchRule,
    blocking::{Connection, MessageIterator},
    message::Type,
};

const LOGIND_NAME: &str = "org.freedesktop.login1";
const LOGIND_PATH: &str = "/org/freedesktop/login1";
const LOGIND_INTERFACE: &str = "org.freedesktop.login1.Manager";
const SIGNAL_QUEUE_CAPACITY: usize = 64;
const RECONNECT_DELAY: Duration = Duration::from_secs(2);

/// Coordinates shutdown with whichever system-bus connection is currently active.
struct ListenerControl {
    stopping: AtomicBool,
    active_connection: Mutex<Option<Connection>>,
}

impl ListenerControl {
    fn new() -> Self {
        Self {
            stopping: AtomicBool::new(false),
            active_connection: Mutex::new(None),
        }
    }

    fn is_stopping(&self) -> bool {
        self.stopping.load(Ordering::Acquire)
    }

    fn install_connection(&self, connection: &Connection) -> bool {
        if self.is_stopping() {
            return false;
        }
        let Ok(mut active) = self.active_connection.lock() else {
            return false;
        };
        if self.is_stopping() {
            return false;
        }
        *active = Some(connection.clone());
        true
    }

    fn clear_connection(&self) {
        if let Ok(mut active) = self.active_connection.lock() {
            active.take();
        }
    }

    fn stop(&self) {
        self.stopping.store(true, Ordering::Release);
        if let Ok(mut active) = self.active_connection.lock() {
            if let Some(connection) = active.take() {
                let _ = connection.close();
            }
        }
    }
}

/// Owns the reconnecting logind subscription and its worker.
pub(super) struct SessionRemovedListener {
    control: Arc<ListenerControl>,
    worker: Option<JoinHandle<()>>,
}

impl SessionRemovedListener {
    /// Subscribes to the authoritative logind session-removal signal.
    ///
    /// The initial match is installed before this method returns. Subsequent
    /// system-bus failures are retried by the worker until the listener stops.
    pub(super) fn start() -> Result<(Self, Receiver<String>), String> {
        let control = Arc::new(ListenerControl::new());
        let worker_control = Arc::clone(&control);
        let (sender, receiver) = mpsc::sync_channel(SIGNAL_QUEUE_CAPACITY);
        let (ready_sender, ready_receiver) = mpsc::sync_channel(1);
        let worker = thread::Builder::new()
            .name("aurea-logind-session-lifecycle".to_owned())
            .spawn(move || run(worker_control, sender, ready_sender))
            .map_err(|error| format!("logind session listener thread failed: {error}"))?;

        match ready_receiver.recv() {
            Ok(Ok(())) => Ok((
                Self {
                    control,
                    worker: Some(worker),
                },
                receiver,
            )),
            Ok(Err(reason)) => {
                control.stop();
                let _ = worker.join();
                Err(reason)
            }
            Err(_) => {
                control.stop();
                let _ = worker.join();
                Err("logind session listener exited before subscription".to_owned())
            }
        }
    }
}

impl Drop for SessionRemovedListener {
    fn drop(&mut self) {
        self.control.stop();
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

fn run(
    control: Arc<ListenerControl>,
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

    let mut startup_reported = false;
    while !control.is_stopping() {
        let connection = match Connection::system() {
            Ok(connection) => connection,
            Err(error) => {
                let reason = format!("logind system bus connection failed: {error}");
                if !startup_reported {
                    let _ = ready.send(Err(reason));
                    return;
                }
                eprintln!("AureaOS: {reason}; retrying session lifecycle subscription");
                if wait_before_reconnect(&control) {
                    return;
                }
                continue;
            }
        };

        if !control.install_connection(&connection) {
            let _ = connection.close();
            return;
        }

        let messages = match MessageIterator::for_match_rule(
            rule.clone(),
            &connection,
            Some(SIGNAL_QUEUE_CAPACITY),
        ) {
            Ok(messages) => messages,
            Err(error) => {
                control.clear_connection();
                let _ = connection.close();
                let reason = format!("logind SessionRemoved subscription failed: {error}");
                if !startup_reported {
                    let _ = ready.send(Err(reason));
                    return;
                }
                eprintln!("AureaOS: {reason}; retrying session lifecycle subscription");
                if wait_before_reconnect(&control) {
                    return;
                }
                continue;
            }
        };

        if !startup_reported {
            if ready.send(Ok(())).is_err() {
                control.stop();
                control.clear_connection();
                let _ = connection.close();
                return;
            }
            startup_reported = true;
        }

        for message in messages {
            if control.is_stopping() {
                break;
            }
            let Ok(message) = message else {
                break;
            };
            let Ok((session_id, _object_path)) =
                message.body().deserialize::<(String, zbus::zvariant::OwnedObjectPath)>()
            else {
                continue;
            };
            if session_id.is_empty()
                || session_id.len() > 128
                || session_id.chars().any(char::is_control)
            {
                continue;
            }

            // Backpressure is preferable to silently dropping an authoritative
            // logout event. Retry without blocking the worker indefinitely so
            // shutdown can always interrupt a full queue.
            let mut pending = session_id;
            loop {
                if control.is_stopping() {
                    break;
                }
                match sender.try_send(pending) {
                    Ok(()) => break,
                    Err(mpsc::TrySendError::Disconnected(_)) => {
                        control.stop();
                        break;
                    }
                    Err(mpsc::TrySendError::Full(returned)) => {
                        pending = returned;
                        thread::sleep(Duration::from_millis(10));
                    }
                }
            }
            if control.is_stopping() {
                break;
            }
        }

        control.clear_connection();
        let _ = connection.close();
        if !control.is_stopping() {
            eprintln!("AureaOS: logind session lifecycle connection lost; reconnecting");
            if wait_before_reconnect(&control) {
                return;
            }
        }
    }
}

fn wait_before_reconnect(control: &ListenerControl) -> bool {
    let mut remaining = RECONNECT_DELAY;
    while !remaining.is_zero() && !control.is_stopping() {
        let slice = remaining.min(Duration::from_millis(100));
        thread::sleep(slice);
        remaining = remaining.saturating_sub(slice);
    }
    control.is_stopping()
}
