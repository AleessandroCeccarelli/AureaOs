// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — AURORA Input API
// Copyright (C) 2026 Alessandro Ceccarelli

//! Public, backend-neutral contracts for direct-touch input services.
//!
//! These types describe AureaOS contact identity and lifecycle semantics.
//! Protocol-specific slot identifiers belong to protocol adapters and must
//! never be used as stable AureaOS contact identities.

use std::time::Instant;

use super::InputDeviceId;

/// Stable AureaOS identity for one physical contact on an input device.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TouchContactId {
    /// Device that originated the physical contact.
    pub device: InputDeviceId,
    /// Monotonically allocated contact sequence within the owning service.
    pub sequence: u64,
}

/// Classification returned when a contact ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TouchContactEnd {
    /// A short, stationary contact eligible for tap activation.
    Tap,
    /// The contact moved beyond the tap threshold.
    Moved,
    /// The contact remained active beyond the tap duration.
    Held,
}

/// Update emitted while a contact remains active.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TouchContactUpdate {
    /// The contact moved beyond the tap threshold.
    Moved,
    /// The contact qualified as a long press.
    LongPress,
}

/// Public contract implemented by AureaOS direct-touch contact services.
///
/// Implementations own contact lifecycle and gesture qualification. They
/// must not expose Wayland seat slots, libinput slot numbers, or compositor
/// object identifiers as contact identity.
pub trait TouchContactService {
    /// Starts a physical contact. Duplicate IDs and invalid coordinates fail.
    fn begin(&mut self, id: TouchContactId, location: (f64, f64), time: u32) -> bool;

    /// Updates a contact and reports movement or a long press at most once.
    fn update(
        &mut self,
        id: TouchContactId,
        location: (f64, f64),
        time: u32,
    ) -> Option<TouchContactUpdate>;

    /// Returns stationary contacts whose monotonic long-press deadline elapsed.
    fn poll_long_presses(&mut self, now: Instant) -> Vec<TouchContactId>;

    /// Returns the original logical position of an active contact.
    fn origin(&self, id: TouchContactId) -> Option<(f64, f64)>;

    /// Ends a contact and classifies its completion.
    fn finish(&mut self, id: TouchContactId, time: u32) -> Option<TouchContactEnd>;

    /// Cancels every active contact belonging to one disconnected device.
    fn cancel_device(&mut self, device: InputDeviceId) -> usize;

    /// Cancels every active contact.
    fn cancel_all(&mut self) -> usize;

    /// Returns the number of active physical contacts.
    fn active_count(&self) -> usize;
}
