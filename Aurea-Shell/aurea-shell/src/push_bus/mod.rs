// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2026 Alessandro Ceccarelli

//! Session-bus binding of the push system (UnifiedPush D-Bus API).
//!
//! Applications talk to the AureaOS distributor exactly as they would to any
//! UnifiedPush distributor, so existing UnifiedPush-capable Linux apps work
//! unchanged. The logic lives in `aurea-push`; this module only carries it
//! over the bus. One file, one responsibility:
//!
//! - `wire`: every name and result string of the bus protocol, in one place
//! - `distributor`: the `Register` / `Unregister` methods apps call
//! - `delivery`: the `DeliverySink` that calls apps back (`Message`, `NewEndpoint`)
//! - `session`: owns the distributor bus name and wires manager, transport and sink

mod delivery;
mod distributor;
mod session;
mod wire;

pub use delivery::BusDeliverySink;
pub use session::PushBusSession;
