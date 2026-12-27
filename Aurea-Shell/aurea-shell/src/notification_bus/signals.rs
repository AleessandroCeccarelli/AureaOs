// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2026 Alessandro Ceccarelli

//! Turns service lifecycle events into the `NotificationClosed` and
//! `ActionInvoked` signals applications listen for.

use std::sync::mpsc::Receiver;
use std::sync::{Arc, Mutex, PoisonError};

use aurea_desktop_api::notifications::NotificationLifecycleEvent;

use super::id_map::IdMap;

pub(super) const OBJECT_PATH: &str = "/org/freedesktop/Notifications";
pub(super) const INTERFACE: &str = "org.freedesktop.Notifications";

/// freedesktop `NotificationClosed` reasons.
const REASON_EXPIRED: u32 = 1;
const REASON_DISMISSED: u32 = 2;

/// What to emit for an event, once its numeric id is known.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum BusSignal {
    Closed { id: u32, reason: u32 },
    Action { id: u32, key: String },
    Token { id: u32, token: String },
}

/// Pure translation of one lifecycle event; `None` for events with no signal.
pub(super) fn signal_for(
    event: &NotificationLifecycleEvent,
    ids: &Mutex<IdMap>,
) -> Option<BusSignal> {
    let mut ids = ids.lock().unwrap_or_else(PoisonError::into_inner);
    match event {
        NotificationLifecycleEvent::Dismissed { id } => {
            let numeric = ids.numeric(id)?;
            ids.forget(numeric);
            Some(BusSignal::Closed {
                id: numeric,
                reason: REASON_DISMISSED,
            })
        }
        NotificationLifecycleEvent::Expired { id } => {
            let numeric = ids.numeric(id)?;
            ids.forget(numeric);
            Some(BusSignal::Closed {
                id: numeric,
                reason: REASON_EXPIRED,
            })
        }
        NotificationLifecycleEvent::ActionInvoked { id, action_id } => Some(BusSignal::Action {
            id: ids.numeric(id)?,
            key: action_id.clone(),
        }),
        NotificationLifecycleEvent::ActivationToken { id, token } => Some(BusSignal::Token {
            id: ids.numeric(id)?,
            token: token.clone(),
        }),
        NotificationLifecycleEvent::Published { .. }
        | NotificationLifecycleEvent::HistoryCleared => None,
    }
}

/// Runs until the service drops its event sender, emitting signals on `connection`.
pub(super) fn forward_events(
    events: Receiver<NotificationLifecycleEvent>,
    ids: Arc<Mutex<IdMap>>,
    connection: zbus::blocking::Connection,
) {
    while let Ok(event) = events.recv() {
        let Some(signal) = signal_for(&event, &ids) else {
            continue;
        };
        let result = match signal {
            BusSignal::Closed { id, reason } => connection.emit_signal(
                None::<&str>,
                OBJECT_PATH,
                INTERFACE,
                "NotificationClosed",
                &(id, reason),
            ),
            BusSignal::Token { id, token } => connection.emit_signal(
                None::<&str>,
                OBJECT_PATH,
                INTERFACE,
                "ActivationToken",
                &(id, token),
            ),
            BusSignal::Action { id, key } => connection.emit_signal(
                None::<&str>,
                OBJECT_PATH,
                INTERFACE,
                "ActionInvoked",
                &(id, key),
            ),
        };
        if let Err(error) = result {
            eprintln!("AureaOS: notification signal could not be sent: {error}");
        }
    }
}

#[cfg(test)]
#[path = "../../tests/unit/notification_bus_signals_tests.rs"]
mod tests;
