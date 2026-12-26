// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Notification Client
// Copyright (C) 2026 Alessandro Ceccarelli

//! Thread that owns the bus connection, so callers never touch D-Bus directly.

use std::collections::HashMap;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread;

use aurea_desktop_api::notifications::{NotificationError, NotificationRequest};
use zbus::blocking::Connection;
use zbus::blocking::connection::Builder;
use zbus::zvariant::Value;

use crate::listener::OwnIds;
use crate::translate::{error_for_name, flatten_actions, urgency_byte};

const DEST: &str = "org.freedesktop.Notifications";
pub(crate) const PATH: &str = "/org/freedesktop/Notifications";

pub(crate) enum Job {
    Publish {
        request: NotificationRequest,
        reply: Sender<Result<u32, NotificationError>>,
    },
    Close {
        number: u32,
        reply: Sender<Result<(), NotificationError>>,
    },
}

/// Where the worker connects.
#[derive(Clone)]
pub(crate) enum BusTarget {
    Session,
    Address(String),
}

pub(crate) fn spawn(app_name: String, target: BusTarget, own: OwnIds) -> Sender<Job> {
    let (sender, receiver) = channel();
    thread::Builder::new()
        .name("aurea-notification-client".to_owned())
        .spawn(move || run(&app_name, &target, &own, &receiver))
        .ok();
    sender
}

pub(crate) fn connect(target: &BusTarget) -> Option<Connection> {
    match target {
        BusTarget::Session => Connection::session().ok(),
        BusTarget::Address(address) => Builder::address(address.as_str()).ok()?.build().ok(),
    }
}

fn run(app_name: &str, target: &BusTarget, own: &OwnIds, jobs: &Receiver<Job>) {
    let mut connection: Option<Connection> = None;
    while let Ok(job) = jobs.recv() {
        // Connect lazily and retry on the next job after a failure, so an
        // application started before the bus is ready recovers on its own.
        if connection.is_none() {
            connection = connect(target);
        }
        let result = match &connection {
            Some(bus) => handle(bus, app_name, own, job),
            None => {
                fail(job);
                continue;
            }
        };
        if result.is_err() {
            connection = None;
        }
    }
}

fn fail(job: Job) {
    match job {
        Job::Publish { reply, .. } => {
            let _ = reply.send(Err(NotificationError::Unavailable));
        }
        Job::Close { reply, .. } => {
            let _ = reply.send(Err(NotificationError::Unavailable));
        }
    }
}

/// Returns `Err` only when the connection itself looks broken.
fn handle(bus: &Connection, app_name: &str, own: &OwnIds, job: Job) -> Result<(), ()> {
    match job {
        Job::Publish { request, reply } => {
            let mut hints: HashMap<&str, Value<'_>> = HashMap::new();
            hints.insert("urgency", Value::U8(urgency_byte(request.urgency())));
            let outcome = bus.call_method(
                Some(DEST),
                PATH,
                Some(DEST),
                "Notify",
                &(
                    app_name,
                    0u32,
                    "",
                    request.title(),
                    request.body().unwrap_or(""),
                    flatten_actions(&request),
                    hints,
                    -1i32,
                ),
            );
            let (answer, broken) = match outcome {
                Ok(message) => match message.body().deserialize::<u32>() {
                    Ok(number) => {
                        own.lock()
                            .unwrap_or_else(std::sync::PoisonError::into_inner)
                            .insert(number);
                        (Ok(number), false)
                    }
                    Err(_) => (Err(NotificationError::Unavailable), false),
                },
                Err(error) => classify(&error),
            };
            let _ = reply.send(answer);
            if broken { Err(()) } else { Ok(()) }
        }
        Job::Close { number, reply } => {
            let outcome =
                bus.call_method(Some(DEST), PATH, Some(DEST), "CloseNotification", &number);
            let (answer, broken) = match outcome {
                Ok(_) => (Ok(()), false),
                Err(error) => {
                    let (mapped, broken) = classify(&error);
                    (mapped.map(|_: u32| ()), broken)
                }
            };
            let _ = reply.send(answer);
            if broken { Err(()) } else { Ok(()) }
        }
    }
}

/// Splits a call failure into the contract error and "connection is broken".
fn classify(error: &zbus::Error) -> (Result<u32, NotificationError>, bool) {
    match error {
        zbus::Error::MethodError(name, _, _) => (Err(error_for_name(name.as_str())), false),
        _ => (Err(NotificationError::Unavailable), true),
    }
}
