// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! AureaOS-owned tablet protocol state.
//!
//! This module is deliberately independent from renderer, input-provider and
//! third-party compositor abstractions. It owns the protocol-facing identity,
//! lifecycle and ordered event stream for physical tablet tools.

mod device_registry;
mod event;
mod identity;
mod manager;
mod pad_manager;
mod tool_state;

#[cfg(test)]
mod tests;

pub(crate) use device_registry::TabletDeviceRegistry;
pub(crate) use event::NativeTabletEvent;
pub(crate) use identity::NativeTabletToolId;
pub(crate) use manager::NativeTabletProtocol;
pub(crate) use pad_manager::{NativeTabletPadLifecycleEvent, NativeTabletPadManager};
pub(super) use tool_state::NativeTabletTool;
