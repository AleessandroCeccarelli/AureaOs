// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

//! Backend-independent input events and event lineage.

use super::DeviceInstanceId;

/// Monotonic timestamp in microseconds from the provider's clock domain.
///
/// The Linux adapter must normalize provider timestamps into this unit without
/// converting them to wall-clock time. Clock-domain conversion, if required,
/// belongs at the provider boundary.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct InputEventTimestampMicros(pub u64);

/// Monotonic sequence number scoped to one device connection generation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct InputEventSequence(pub u64);

/// Press/release state for a physical key or pointer button.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum InputButtonState {
    Pressed,
    Released,
}

/// Direction reported for a pointer axis.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum InputAxisDirection {
    Identical,
    Inverted,
}

/// Physical/logical source of a scroll axis event.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum InputAxisSource {
    Wheel,
    Finger,
    Continuous,
    WheelTilt,
    Unknown,
}

/// Normalized pointer-axis sample. Values are optional because a provider may
/// report only one axis or only high-resolution wheel units.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PointerAxis {
    pub horizontal: Option<f64>,
    pub vertical: Option<f64>,
    pub horizontal_v120: Option<i32>,
    pub vertical_v120: Option<i32>,
    pub source: InputAxisSource,
    pub horizontal_direction: InputAxisDirection,
    pub vertical_direction: InputAxisDirection,
}

/// Technology-independent gesture family.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum InputGestureKind {
    Swipe,
    Pinch,
    Hold,
}

/// Lifecycle phase of a recognized gesture.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum InputGesturePhase {
    Begin,
    Update,
    End,
}

/// Semantic class of a physical tablet tool.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum InputTabletToolType {
    Pen,
    Eraser,
    Brush,
    Pencil,
    Airbrush,
    Mouse,
    Lens,
    Totem,
    Unknown,
}

/// Tablet-tool event family emitted by libinput.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum InputTabletEventKind {
    Axis,
    ProximityIn,
    ProximityOut,
    TipDown,
    TipUp,
    Button,
}

/// Origin of a tablet-pad ring or strip interaction.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum InputTabletPadAxisSource {
    Unknown,
    Finger,
}

/// Native tablet-pad control event. Button numbers are sequential pad indices,
/// not Linux key/button codes. Ring positions are degrees; strip positions are
/// normalized to [0, 1], except -1.0 which terminates a finger interaction.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum InputTabletPadEvent {
    Button {
        timestamp: InputEventTimestampMicros,
        button: u32,
        state: InputButtonState,
        mode: u32,
    },
    /// Semantic Linux key exposed by a tablet pad (distinct from sequential pad buttons).
    Key {
        timestamp: InputEventTimestampMicros,
        key_code: u32,
        state: InputButtonState,
    },
    Ring {
        timestamp: InputEventTimestampMicros,
        ring: u32,
        position_degrees: f64,
        source: InputTabletPadAxisSource,
        mode: u32,
    },
    Strip {
        timestamp: InputEventTimestampMicros,
        strip: u32,
        position: f64,
        source: InputTabletPadAxisSource,
        mode: u32,
    },
}

impl InputTabletPadEvent {
    pub const fn timestamp(self) -> InputEventTimestampMicros {
        match self {
            Self::Button { timestamp, .. }
            | Self::Key { timestamp, .. }
            | Self::Ring { timestamp, .. }
            | Self::Strip { timestamp, .. } => timestamp,
        }
    }
}

/// Technology-independent keyboard, pointing, gesture and tablet event payloads.
///
/// Key/button codes retain the Linux input-event code namespace at the Linux
/// adapter boundary; consumers must not mistake them for Wayland keysyms.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum InputEvent {
    KeyboardKey {
        timestamp: InputEventTimestampMicros,
        key_code: u32,
        state: InputButtonState,
    },
    PointerMotion {
        timestamp: InputEventTimestampMicros,
        delta_x: f64,
        delta_y: f64,
        unaccelerated_delta_x: f64,
        unaccelerated_delta_y: f64,
    },
    PointerButton {
        timestamp: InputEventTimestampMicros,
        button_code: u32,
        state: InputButtonState,
    },
    PointerAxis {
        timestamp: InputEventTimestampMicros,
        axis: PointerAxis,
    },
    /// Tablet-pad buttons, rings and strips, including the active pad mode.
    TabletPad(InputTabletPadEvent),
    /// Tablet pen/tool sample. Position is normalized but not clamped because
    /// tablets may legitimately report out-of-bounds motion near their edges.
    TabletTool {
        timestamp: InputEventTimestampMicros,
        kind: InputTabletEventKind,
        tool_serial: u64,
        tool_id: u64,
        hardware_serial: u64,
        hardware_id_wacom: u64,
        has_pressure: bool,
        has_tilt: bool,
        tool_type: InputTabletToolType,
        x: Option<f64>,
        y: Option<f64>,
        pressure: Option<f64>,
        distance: Option<f64>,
        tilt_x: Option<f64>,
        tilt_y: Option<f64>,
        rotation_degrees: Option<f64>,
        slider: Option<f64>,
        wheel_delta_degrees: Option<f64>,
        button_code: Option<u32>,
        button_state: Option<InputButtonState>,
    },
    /// Recognized touchpad gesture. Deltas are present on updates only.
    Gesture {
        timestamp: InputEventTimestampMicros,
        kind: InputGestureKind,
        phase: InputGesturePhase,
        fingers: u32,
        delta_x: Option<f64>,
        delta_y: Option<f64>,
        scale: Option<f64>,
        angle_delta_degrees: Option<f64>,
        cancelled: Option<bool>,
    },
    /// Direct-touch contact began; coordinates are normalized to [0, 1].
    TouchDown {
        timestamp: InputEventTimestampMicros,
        slot: u32,
        x: f64,
        y: f64,
    },
    /// Direct-touch contact moved; coordinates are normalized to [0, 1].
    TouchMotion {
        timestamp: InputEventTimestampMicros,
        slot: u32,
        x: f64,
        y: f64,
    },
    /// Direct-touch contact ended.
    TouchUp {
        timestamp: InputEventTimestampMicros,
        slot: u32,
    },
    /// Provider cancelled all active contacts for this device.
    TouchCancel {
        timestamp: InputEventTimestampMicros,
    },
    /// End of one provider touch frame.
    TouchFrame {
        timestamp: InputEventTimestampMicros,
    },
}

impl InputEvent {
    /// Returns the provider timestamp carried by this event.
    pub const fn timestamp(self) -> InputEventTimestampMicros {
        match self {
            Self::KeyboardKey { timestamp, .. }
            | Self::PointerMotion { timestamp, .. }
            | Self::PointerButton { timestamp, .. }
            | Self::PointerAxis { timestamp, .. }
            | Self::Gesture { timestamp, .. }
            | Self::TabletTool { timestamp, .. }
            | Self::TabletPad(InputTabletPadEvent::Button { timestamp, .. })
            | Self::TabletPad(InputTabletPadEvent::Key { timestamp, .. })
            | Self::TabletPad(InputTabletPadEvent::Ring { timestamp, .. })
            | Self::TabletPad(InputTabletPadEvent::Strip { timestamp, .. })
            | Self::TouchDown { timestamp, .. }
            | Self::TouchMotion { timestamp, .. }
            | Self::TouchUp { timestamp, .. }
            | Self::TouchCancel { timestamp }
            | Self::TouchFrame { timestamp } => timestamp,
        }
    }
}

/// Immutable lineage attached at backend ingress and preserved across handoffs.
#[derive(Debug, Clone, PartialEq)]
pub struct InputEventEnvelope<T> {
    device: DeviceInstanceId,
    sequence: InputEventSequence,
    frame: Option<u64>,
    payload: T,
}

impl<T> InputEventEnvelope<T> {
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

    pub const fn device(&self) -> DeviceInstanceId {
        self.device
    }
    pub const fn sequence(&self) -> InputEventSequence {
        self.sequence
    }
    pub const fn frame(&self) -> Option<u64> {
        self.frame
    }
    pub const fn payload(&self) -> &T {
        &self.payload
    }

    pub fn map<U>(self, transform: impl FnOnce(T) -> U) -> InputEventEnvelope<U> {
        InputEventEnvelope {
            device: self.device,
            sequence: self.sequence,
            frame: self.frame,
            payload: transform(self.payload),
        }
    }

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

    #[test]
    fn normalized_events_keep_timestamp_and_physical_codes() {
        let event = InputEvent::KeyboardKey {
            timestamp: InputEventTimestampMicros(123_456),
            key_code: 30,
            state: InputButtonState::Pressed,
        };

        assert_eq!(event.timestamp(), InputEventTimestampMicros(123_456));
        assert!(matches!(
            event,
            InputEvent::KeyboardKey {
                key_code: 30,
                state: InputButtonState::Pressed,
                ..
            }
        ));
    }

    #[test]
    fn touch_events_preserve_slot_coordinates_and_timestamp() {
        let down = InputEvent::TouchDown {
            timestamp: InputEventTimestampMicros(987_654),
            slot: u32::MAX,
            x: 0.25,
            y: 0.75,
        };

        assert_eq!(down.timestamp(), InputEventTimestampMicros(987_654));
        assert!(matches!(
            down,
            InputEvent::TouchDown {
                slot: u32::MAX,
                x: 0.25,
                y: 0.75,
                ..
            }
        ));

        let motion = InputEvent::TouchMotion {
            timestamp: InputEventTimestampMicros(987_777),
            slot: u32::MAX,
            x: 0.5,
            y: 0.5,
        };
        assert!(matches!(
            motion,
            InputEvent::TouchMotion { slot: u32::MAX, .. }
        ));

        let up = InputEvent::TouchUp {
            timestamp: InputEventTimestampMicros(987_999),
            slot: u32::MAX,
        };
        assert_eq!(up.timestamp(), InputEventTimestampMicros(987_999));
        assert!(matches!(up, InputEvent::TouchUp { slot: u32::MAX, .. }));
    }

    #[test]
    fn pointer_axis_can_preserve_high_resolution_and_direction() {
        let axis = PointerAxis {
            horizontal: None,
            vertical: Some(1.0),
            horizontal_v120: None,
            vertical_v120: Some(30),
            source: InputAxisSource::Wheel,
            horizontal_direction: InputAxisDirection::Identical,
            vertical_direction: InputAxisDirection::Inverted,
        };

        assert_eq!(axis.vertical_v120, Some(30));
        assert_eq!(axis.vertical_direction, InputAxisDirection::Inverted);
    }
}
