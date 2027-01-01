// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Font Catalog Client
// Copyright (C) 2026 Alessandro Ceccarelli

//! Bounded catalog invalidation listener with service-owner reconnect.

use std::{
    sync::{Arc, mpsc::{self, Receiver, Sender, SyncSender}},
    thread,
    time::Duration,
};

use aurea_desktop_api::fonts::{FontCatalogChange, FontCatalogGeneration};
use zbus::{
    MatchRule, Message,
    blocking::{Connection, MessageIterator},
    message::Type,
};

use super::{BUS_NAME, INTERFACE, OBJECT_PATH, FontCatalogManager};
use super::manager::BusTarget;

const RECONNECT_DELAY: Duration = Duration::from_secs(2);
const SIGNAL_QUEUE_CAPACITY: usize = 1;

pub(crate) fn start_listener(manager: Arc<FontCatalogManager>) -> Receiver<FontCatalogChange> {
    let (sender, receiver) = mpsc::sync_channel(SIGNAL_QUEUE_CAPACITY);
    let _ = thread::Builder::new()
        .name("aurea-font-catalog-client".to_owned())
        .spawn(move || run(manager, sender));
    receiver
}

fn subscribe(target: &BusTarget) -> Option<(Connection, MessageIterator)> {
    let connection = match target {
        BusTarget::Session => Connection::session().ok()?,
        BusTarget::Address(address) => zbus::blocking::connection::Builder::address(address.as_str()).ok()?.build().ok()?,
    };
    let rule = MatchRule::builder()
        .msg_type(Type::Signal)
        .sender(BUS_NAME).ok()?
        .interface(INTERFACE).ok()?
        .path(OBJECT_PATH).ok()?
        .build();
    let messages = MessageIterator::for_match_rule(rule, &connection, None).ok()?;
    Some((connection, messages))
}

fn run(manager: Arc<FontCatalogManager>, sender: SyncSender<FontCatalogChange>) {
    let mut last_generation = 0;
    loop {
        let Some((_connection, messages)) = subscribe(&manager.target) else {
            thread::sleep(RECONNECT_DELAY);
            continue;
        };

        // Install the signal match before reading the initial generation. Any
        // publication racing with this call is queued by D-Bus and then
        // coalesced by the monotonic generation check below.
        if let Ok(connection) = manager.connection.lock() {
            if let Ok(message) = connection.call_method(
                Some(BUS_NAME), OBJECT_PATH, Some(INTERFACE), "ListFaces",
                &(0u64, "", 1u16),
            ) {
                if let Ok((generation, _, _, _)) = message.body().deserialize::<(
                    u64, Vec<(u64, String, String, u16, u32, u32, Vec<(String, i32, i32, i32)>, String, String)>, String, bool
                )>() {
                    if generation > last_generation {
                        last_generation = generation;
                        if !send_latest(&sender, FontCatalogChange { generation: FontCatalogGeneration(generation) }) {
                            return;
                        }
                    }
                }
            }
        }

        for message in messages {
            let Ok(message) = message else { break };
            if let Some(generation) = translate(&message)
                && generation > last_generation
            {
                last_generation = generation;
                if sender.send(FontCatalogChange { generation: FontCatalogGeneration(generation) }).is_err() {
                    return;
                }
            }
        }
        thread::sleep(RECONNECT_DELAY);
    }
}

fn translate(message: &Message) -> Option<u64> {
    if message.header().member()?.as_str() != "CatalogChanged" {
        return None;
    }
    let (generation, _kind): (u64, String) = message.body().deserialize().ok()?;
    Some(generation)
}

/// Keeps at most one pending invalidation while preserving the newest generation.
fn send_latest(sender: &SyncSender<FontCatalogChange>, mut change: FontCatalogChange) -> bool {
    loop {
        match sender.try_send(change) {
            Ok(()) => return true,
            Err(mpsc::TrySendError::Disconnected(_)) => return false,
            Err(mpsc::TrySendError::Full(returned)) => {
                change = returned;
                thread::sleep(Duration::from_millis(25));
            }
        }
    }
}
