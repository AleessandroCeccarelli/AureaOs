// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Stable identity and lifecycle phase for one physical interaction.

use aurea_desktop_api::input::InputDeviceId;

use super::{InteractionOwner, InputSource};

/// Identifies one independent sequence from one physical device.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct InteractionKey {
    pub device: InputDeviceId,
    /// Contact slot, button sequence, pen tool sequence, or provider sequence.
    pub sequence: u64,
}

/// Lifecycle transition reported by a provider adapter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InteractionPhase {
    Began {
        source: InputSource,
        owner: InteractionOwner,
    },
    Updated,
    Ended,
    Cancelled,
}
