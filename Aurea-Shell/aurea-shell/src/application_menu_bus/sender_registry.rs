// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2026 Alessandro Ceccarelli

//! Bounded registry for authenticated application-menu D-Bus senders.

use std::collections::HashMap;

use aurea_desktop_api::application::UnixPeerCredentials;
use aurea_security::{LinuxSessionBusCallerResolver, ResolvedSessionBusCaller};
use zbus::message::Header;

/// Maximum number of live application-menu D-Bus connections retained.
pub const MAX_APPLICATION_MENU_SENDERS: usize = 256;

/// Fail-closed outcomes from sender authentication and registration.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ApplicationMenuSenderRegistryError {
    MissingSender,
    InvalidUniqueSender,
    IdentityUnavailable,
    WaylandPeerMismatch,
    CapacityReached,
}

/// A sender record retains the authenticated identity and its process pin.
struct SenderRecord {
    caller: ResolvedSessionBusCaller,
    wayland_peer: UnixPeerCredentials,
}

/// Owns the association between a unique D-Bus sender and its verified
/// process instance. It deliberately does not infer window focus.
#[derive(Default)]
pub struct ApplicationMenuSenderRegistry {
    senders: HashMap<String, SenderRecord>,
}

impl ApplicationMenuSenderRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    /// Authenticates the sender from the actual message header and registers
    /// it only when its pinned process tuple exactly matches a live,
    /// compositor-verified Wayland peer tuple.
    ///
    /// The caller must obtain `wayland_peer` from the compositor's
    /// `verified_peer_for` path. Never pass credentials decoded from IPC.
    pub fn authenticate_and_register(
        &mut self,
        header: &Header<'_>,
        resolver: &LinuxSessionBusCallerResolver,
        wayland_peer: UnixPeerCredentials,
    ) -> Result<(), ApplicationMenuSenderRegistryError> {
        let sender = header
            .sender()
            .ok_or(ApplicationMenuSenderRegistryError::MissingSender)?
            .to_string();

        if !is_unique_sender(&sender) {
            return Err(ApplicationMenuSenderRegistryError::InvalidUniqueSender);
        }

        let caller = resolver
            .resolve_with_peer(&sender)
            .map_err(|_| ApplicationMenuSenderRegistryError::IdentityUnavailable)?;

        let matches = caller
            .matches_wayland_peer(wayland_peer)
            .map_err(|_| ApplicationMenuSenderRegistryError::IdentityUnavailable)?;
        if !matches {
            return Err(ApplicationMenuSenderRegistryError::WaylandPeerMismatch);
        }

        if !self.senders.contains_key(&sender)
            && self.senders.len() >= MAX_APPLICATION_MENU_SENDERS
        {
            return Err(ApplicationMenuSenderRegistryError::CapacityReached);
        }

        // Replacing an existing record is safe only after the new sender
        // has independently passed the complete authentication procedure.
        self.senders.insert(
            sender,
            SenderRecord {
                caller,
                wayland_peer,
            },
        );
        Ok(())
    }

    /// Removes one exact unique sender after an authoritative bus owner-loss
    /// notification. A replacement connection has a different unique name.
    pub fn remove_sender(&mut self, unique_sender: &str) -> bool {
        self.senders.remove(unique_sender).is_some()
    }

    /// Revalidates the retained D-Bus process pin and returns the authenticated
    /// application only while the same sender record remains live.
    pub fn application_for_sender(
        &self,
        unique_sender: &str,
    ) -> Option<&aurea_desktop_api::application::AuthenticatedApplication> {
        let record = self.senders.get(unique_sender)?;
        record.caller.ensure_process_alive().ok()?;
        Some(record.caller.application())
    }

    /// Returns the exact process tuple associated with a registered sender
    /// after rechecking the retained D-Bus process pin.
    pub fn peer_for_sender(&self, unique_sender: &str) -> Option<UnixPeerCredentials> {
        let record = self.senders.get(unique_sender)?;
        record.caller.ensure_process_alive().ok()?;
        Some(record.wayland_peer)
    }

    /// Drops every sender record when lifecycle tracking becomes unreliable.
    pub fn clear(&mut self) {
        self.senders.clear();
    }

    /// Removes records whose retained D-Bus process pins are no longer alive.
    pub fn reap_exited_processes(&mut self) {
        self.senders
            .retain(|_, record| record.caller.ensure_process_alive().is_ok());
    }

    pub fn len(&self) -> usize {
        self.senders.len()
    }

    pub fn is_empty(&self) -> bool {
        self.senders.is_empty()
    }
}

fn is_unique_sender(sender: &str) -> bool {
    sender.len() <= 255
        && sender.starts_with(':')
        && sender.len() > 1
        && sender[1..].split('.').all(|part| {
            !part.is_empty()
                && part
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_')
        })
}
