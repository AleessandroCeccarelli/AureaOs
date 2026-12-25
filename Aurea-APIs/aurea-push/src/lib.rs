// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Push
// Copyright (C) 2026 Alessandro Ceccarelli

//! UnifiedPush distributor core for AureaOS.
//!
//! Push is how a server wakes an application that is not running. AureaOS
//! follows the open UnifiedPush model: the user chooses the push server
//! (self-hosted or public, ntfy-compatible), and AureaOS acts as the
//! *distributor* on the device. There is no central AureaOS service and no
//! mandatory vendor.
//!
//! One responsibility per module:
//!
//! | Module | Responsibility |
//! |---|---|
//! | `model` | Tokens, endpoints, registrations, messages |
//! | `topic` | Unguessable per-registration topics |
//! | `server` | Push server address and endpoint URLs |
//! | `registrations` | The set of registrations (in memory) |
//! | `registration_file` | Text persistence format |
//! | `registration_store` | Atomic file storage |
//! | `ntfy` | Parsing of the server event stream |
//! | `backoff` | Reconnect delays |
//! | `transport` | `PushTransport` contract |
//! | `ntfy_http` | HTTP streaming transport |
//! | `sink` | `DeliverySink` contract toward applications |
//! | `manager` | `PushManager`, the single entry point |
//!
//! Nothing here touches D-Bus or the screen: the Shell binds the manager to
//! the `org.unifiedpush.Distributor1` interface and to notifications.

mod backoff;
#[cfg(feature = "ntfy")]
mod base64;
mod manager;
mod model;
#[cfg(feature = "ntfy")]
mod ntfy;
#[cfg(feature = "ntfy")]
mod ntfy_http;
mod registration_file;
mod registration_store;
mod registrations;
mod server;
mod sink;
mod topic;
mod transport;

pub use backoff::Backoff;
pub use manager::{PushError, PushManager, RegisterOutcome};
pub use model::{AppId, ConnectorToken, Endpoint, PushMessage, Registration};
#[cfg(feature = "ntfy")]
pub use ntfy::{NtfyEvent, parse_event};
#[cfg(feature = "ntfy")]
pub use ntfy_http::NtfyHttpTransport;
pub use registration_file::{parse_registrations, render_registrations};
pub use registration_store::RegistrationStore;
pub use registrations::Registrations;
pub use server::{PushServer, ServerError};
pub use sink::DeliverySink;
pub use topic::{is_valid_topic, new_topic};
pub use transport::{PushTransport, Subscription, TransportEvent};

#[cfg(test)]
#[path = "../tests/unit/mod.rs"]
mod tests;
