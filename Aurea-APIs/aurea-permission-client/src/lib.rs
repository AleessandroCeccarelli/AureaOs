// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Permission Client
// Copyright (C) 2027 Alessandro Ceccarelli

//! Application-side access to the trusted AureaOS PermissionBroker1 service.
//!
//! The client never accepts or transmits an application identity. The Shell
//! derives the caller from the authenticated D-Bus message sender.

mod client;

pub use client::{
    PermissionClient, PermissionClientError, PermissionClientGrant,
    DEFAULT_CONSENT_CALL_TIMEOUT,
};
