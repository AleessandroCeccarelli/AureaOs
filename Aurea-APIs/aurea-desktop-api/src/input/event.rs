// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

//! Backend-independent event lineage carried through the AureaOS input pipeline.

use super::DeviceInstanceId;

/// Monotonic sequence number scoped to one device connection generation.
///
/// A new connection starts a new sequence. This value is not a hardware identity
/// and must not be persisted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct InputEventSequence(pub u64);

/// Immutable lineage attached to an input payload at backend ingress.
///
/// The connection identity must be captured when the backend event first enters
/// AureaOS. Consumers must validate this captured identity before changing
/// device state or producing protocol effects; they must never replace it with
/// a fresh lookup of the currently connected device.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InputEventEnvelope<T> {
    device: DeviceInstanceId,
    sequence: InputEventSequence,
    frame: Option<u64>,
    payload: T,
}

impl<T> InputEventEnvelope<T> {
    /// Creates an event envelope using identity and sequence captured at ingress.
    pub const fn new(
        device: DeviceInstanceId,
        sequence: InputEventSequence,
        frame: Option<u64>,
        payload: T,
    ) -> Self {
        Self {
            device,
            sequence,
            frame,
            payload,
        }
    }

    /// Returns the connection generation that produced this event.
    pub const fn device(&self) -> DeviceInstanceId {
        self.device
    }

    /// Returns this event's sequence within the connection generation.
    pub const fn sequence(&self) -> InputEventSequence {
        self.sequence
    }

    /// Returns the optional backend frame/group identifier.
    pub const fn frame(&self) -> Option<u64> {
        self.frame
    }

    /// Borrows the typed payload without losing its lineage.
    pub const fn payload(&self) -> &T {
        &self.payload
    }

    /// Transforms the payload while preserving its original lineage.
    pub fn map<U>(self, transform: impl FnOnce(T) -> U) -> InputEventEnvelope<U> {
        InputEventEnvelope {
            device: self.device,
            sequence: self.sequence,
            frame: self.frame,
            payload: transform(self.payload),
        }
    }

    /// Splits the envelope into its lineage and owned payload.
    pub fn into_parts(self) -> (DeviceInstanceId, InputEventSequence, Option<u64>, T) {
        (self.device, self.sequence, self.frame, self.payload)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::{BackendInstanceId, DeviceRuntimeKey};

    fn device() -> DeviceInstanceId {
        DeviceInstanceId::new(DeviceRuntimeKey::new(BackendInstanceId(4), 12), 3)
    }

    #[test]
    fn mapping_preserves_connection_sequence_and_frame() {
        let event = InputEventEnvelope::new(device(), InputEventSequence(9), Some(2), 41_u32);
        let mapped = event.map(|value| value.to_string());

        assert_eq!(mapped.device(), device());
        assert_eq!(mapped.sequence(), InputEventSequence(9));
        assert_eq!(mapped.frame(), Some(2));
        assert_eq!(mapped.payload(), "41");
    }

    #[test]
    fn envelope_keeps_payload_and_lineage_together_when_split() {
        let event = InputEventEnvelope::new(device(), InputEventSequence(1), None, "key-down");
        let (source, sequence, frame, payload) = event.into_parts();

        assert_eq!(source, device());
        assert_eq!(sequence, InputEventSequence(1));
        assert_eq!(frame, None);
        assert_eq!(payload, "key-down");
    }
}
