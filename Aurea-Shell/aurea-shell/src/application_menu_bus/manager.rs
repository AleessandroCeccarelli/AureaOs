// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2026 Alessandro Ceccarelli

//! Coordinates authenticated sender registration and owner-loss cleanup.

use std::sync::mpsc::{Receiver, TryRecvError};

use aurea_desktop_api::{
    application::{UnixPeerCredentials},
    desktop::ApplicationMenuBarController,
};
use aurea_security::LinuxSessionBusCallerResolver;
use zbus::blocking::Connection;
use zbus::message::Header;

use super::{
    ApplicationMenuSenderListener, ApplicationMenuSenderRegistry,
    ApplicationMenuSenderRegistryError,
};

/// Results from draining the sender lifecycle event queue.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ApplicationMenuLifecycleError {
    ListenerDisconnected,
}

/// Owns the sender registry, its D-Bus loss listener and the shared menu
/// controller. It deliberately publishes no application menu itself.
pub struct ApplicationMenuBusManager {
    listener: Option<ApplicationMenuSenderListener>,
    owner_losses: Receiver<String>,
    registry: ApplicationMenuSenderRegistry,
    menu_controller: ApplicationMenuBarController,
    lifecycle_healthy: bool,
}

impl ApplicationMenuBusManager {
    /// Starts lifecycle monitoring before exposing the manager to callers.
    pub fn start(
        connection: Connection,
        menu_controller: ApplicationMenuBarController,
    ) -> Result<Self, String> {
        let (listener, owner_losses) = ApplicationMenuSenderListener::start(connection)?;
        Ok(Self {
            listener: Some(listener),
            owner_losses,
            registry: ApplicationMenuSenderRegistry::new(),
            menu_controller,
            lifecycle_healthy: true,
        })
    }

    /// Registers a sender only after the header identity and compositor peer
    /// tuple have passed the existing pinned-process authentication path.
    pub fn authenticate_and_register(
        &mut self,
        header: &Header<'_>,
        resolver: &LinuxSessionBusCallerResolver,
        wayland_peer: UnixPeerCredentials,
    ) -> Result<(), ApplicationMenuSenderRegistryError> {
        if !self.lifecycle_healthy {
            return Err(ApplicationMenuSenderRegistryError::IdentityUnavailable);
        }
        self.registry
            .authenticate_and_register(header, resolver, wayland_peer)
    }

    /// Applies all queued owner-loss events. Any loss conservatively clears
    /// the active menu snapshot because ApplicationId alone cannot distinguish
    /// two live instances of the same application.
    pub fn process_owner_losses(
        &mut self,
    ) -> Result<usize, ApplicationMenuLifecycleError> {
        if !self.lifecycle_healthy {
            return Err(ApplicationMenuLifecycleError::ListenerDisconnected);
        }

        let mut removed = 0;
        loop {
            match self.owner_losses.try_recv() {
                Ok(unique_sender) => {
                    if self.registry.remove_sender(&unique_sender) {
                        removed += 1;
                        self.menu_controller.publish(None);
                    }
                }
                Err(TryRecvError::Empty) => return Ok(removed),
                Err(TryRecvError::Disconnected) => {
                    self.fail_closed();
                    return Err(ApplicationMenuLifecycleError::ListenerDisconnected);
                }
            }
        }
    }

    /// Reaps dead process pins and clears the active menu if any sender died.
    pub fn reap_exited_processes(&mut self) {
        let before = self.registry.len();
        self.registry.reap_exited_processes();
        if self.registry.len() != before {
            self.menu_controller.publish(None);
        }
    }

    /// Returns whether lifecycle monitoring can still be trusted.
    pub fn is_healthy(&self) -> bool {
        self.lifecycle_healthy
    }

    pub fn sender_count(&self) -> usize {
        self.registry.len()
    }

    fn fail_closed(&mut self) {
        self.lifecycle_healthy = false;
        self.registry.clear();
        self.menu_controller.publish(None);
    }

    /// Stops the listener before releasing any sender identity state.
    pub fn stop(mut self) -> Result<(), String> {
        self.fail_closed();
        match self.listener.take() {
            Some(listener) => listener.stop(),
            None => Ok(()),
        }
    }
}
