// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! AureaOS-owned tablet protocol state.
//!
//! This module is deliberately independent from renderer, input-provider and
//! third-party compositor abstractions. It owns the protocol-facing identity,
//! lifecycle and ordered event stream for physical tablet tools.

use std::collections::{HashMap, HashSet, VecDeque};

use aurea_desktop_api::input::{
    InputButtonState, InputDeviceId, InputTabletPadAxisSource, InputTabletPadEvent, InputTabletToolType,
};
use aurea_input::{TabletToolId, TabletToolMetadata, TabletToolUpdate};

mod event;
mod identity;
mod manager;
mod tool_state;

#[cfg(test)]
mod tests;

pub(crate) use event::NativeTabletEvent;
pub(crate) use identity::NativeTabletToolId;
pub(crate) use manager::NativeTabletProtocol;
