// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Notification Client
// Copyright (C) 2026 Alessandro Ceccarelli

//! Receives `ActionInvoked`, `ActivationToken` and `NotificationClosed` for the notifications
//! this client published, on a connection of its own so request/reply calls
//! never wait behind signal traffic.
//!
//! Signals about other applications' notifications are ignored: the service
//! broadcasts them on the bus and numbers are only meaningful to their owner.

use std::collections::HashSet;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use aurea_desktop_api::notifications::NotificationId;
use zbus::blocking::{Connection, MessageIterator};
use zbus::message::Type;
use zbus::{MatchRule, Message};

use crate::events::{CloseReason, NotificationEvent};
use crate::worker::{BusTarget, PATH, connect};

const INTERFACE: &str = "org.freedesktop.Notifications";
const RECONNECT_DELAY: Duration = Duration::from_secs(5);

/// Service-side numbers of the notifications this client published.
pub(crate) type OwnIds = Arc<Mutex<HashSet<u32>>>;

/// Starts listening. The first subscription is made before returning, so a
/// signal sent after this call is not missed; later reconnects happen on the
/// listener thread.
pub(crate) fn start(target: BusTarget, own: OwnIds) -> Receiver<NotificationEvent> {
    let (sender, receiver) = channel();
    let first = subscribe(&target);
    thread::Builder::new()
        .name("aurea-notification-signals".to_owned())
        .spawn(move || run(&target, &own, &sender, first))
        .ok();
    receiver
}

fn subscribe(target: &BusTarget) -> Option<(Connection, MessageIterator)> {
    let connection = connect(target)?;
    let rule = MatchRule::builder()
        .msg_type(Type::Signal)
        .interface(INTERFACE)
        .ok()?
        .path(PATH)
        .ok()?
        .build();
    let messages = MessageIterator::for_match_rule(rule, &connection, None).ok()?;
    Some((connection, messages))
}

fn run(
    target: &BusTarget,
    own: &OwnIds,
    sender: &Sender<NotificationEvent>,
    mut subscription: Option<(Connection, MessageIterator)>,
) {
    loop {
        if let Some((_connection, messages)) = subscription.take() {
            for message in messages {
                let Ok(message) = message else { break };
                if let Some(event) = translate(&message, own)
                    && sender.send(event).is_err()
                {
                    // Nobody listens any more.
                    return;
                }
            }
        }
        thread::sleep(RECONNECT_DELAY);
        subscription = subscribe(target);
    }
}

fn translate(message: &Message, own: &OwnIds) -> Option<NotificationEvent> {
    let header = message.header();
    let member = header.member()?;
    let mut own = own
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    match member.as_str() {
        "ActionInvoked" => {
            let (number, action_id) = message.body().deserialize::<(u32, String)>().ok()?;
            if !own.contains(&number) {
                return None;
            }
            Some(NotificationEvent::ActionInvoked {
                id: NotificationId::new(number.to_string())?,
                action_id,
            })
        }
        "ActivationToken" => {
            let (number, token) = message.body().deserialize::<(u32, String)>().ok()?;
            if !own.contains(&number) || token.is_empty() {
                return None;
            }
            Some(NotificationEvent::ActivationToken {
                id: NotificationId::new(number.to_string())?,
                token,
            })
        }
        "NotificationClosed" => {
            let (number, code) = message.body().deserialize::<(u32, u32)>().ok()?;
            if !own.remove(&number) {
                return None;
            }
            Some(NotificationEvent::Closed {
                id: NotificationId::new(number.to_string())?,
                reason: CloseReason::from_code(code),
            })
        }
        _ => None,
    }
}
