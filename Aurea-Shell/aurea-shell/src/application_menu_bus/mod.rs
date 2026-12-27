// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2026 Alessandro Ceccarelli

//! Authenticated application-menu session-bus ownership.
//!
//! This module contains identity state only. It does not publish menus,
//! select focused windows or deliver application commands.

mod manager;
mod sender_lifecycle;
mod sender_listener;
mod sender_registry;

pub use manager::{ApplicationMenuBusManager, ApplicationMenuLifecycleError};
pub use sender_lifecycle::lost_unique_sender;
pub use sender_listener::ApplicationMenuSenderListener;
pub use sender_registry::{
    ApplicationMenuSenderRegistry, ApplicationMenuSenderRegistryError,
    MAX_APPLICATION_MENU_SENDERS,
};
