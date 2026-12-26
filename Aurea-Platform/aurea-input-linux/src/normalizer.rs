// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Linux Input Backend
// Copyright (C) 2026 Alessandro Ceccarelli

//! Converts supported native libinput event families into AureaOS contracts.

use aurea_desktop_api::input::{
    InputAxisDirection, InputAxisSource, InputButtonState, InputEvent as AureaInputEvent,
    InputEventTimestampMicros, InputTabletPadAxisSource, InputTabletPadEvent, PointerAxis,
};
use input::{
    Event,
    event::{
        Event as LibinputEvent, EventTrait,
        device::DeviceEvent,
        gesture::{
            GestureEndEvent, GestureEvent, GestureEventCoordinates, GestureEventTrait,
            GestureHoldEvent, GesturePinchEvent, GesturePinchEventTrait, GestureSwipeEvent,
        },
        keyboard::{KeyState, KeyboardEvent, KeyboardEventTrait},
        pointer::{
            Axis, ButtonState, PointerButtonEvent, PointerEvent, PointerEventTrait,
            PointerMotionEvent, PointerScrollEvent, PointerScrollWheelEvent,
        },
        tablet_pad::{RingAxisSource, StripAxisSource, TabletPadEvent, TabletPadEventTrait},
        tablet_tool::{
            ProximityState, TabletToolEvent, TabletToolEventTrait, TabletToolType, TipState,
        },
        touch::{TouchEvent, TouchEventPosition, TouchEventSlot, TouchEventTrait},
    },
};

/// Device lifecycle notifications retain the native handle until the
/// compositor has captured its descriptor and completed removal cleanup.
#[derive(Debug)]
pub enum LinuxInputDeviceEvent {
    Added(input::Device),
    Removed(input::Device),
}

/// Extracts device lifecycle notifications without flattening them into an
/// ordinary input sample. The caller must process these in queue order.
pub fn normalize_device_event(event: &Event) -> Option<LinuxInputDeviceEvent> {
    match event {
        LibinputEvent::Device(DeviceEvent::Added(event)) => {
            Some(LinuxInputDeviceEvent::Added(event.device()))
        }
        LibinputEvent::Device(DeviceEvent::Removed(event)) => {
            Some(LinuxInputDeviceEvent::Removed(event.device()))
        }
        _ => None,
    }
}

/// Converts supported raw provider events into technology-independent payloads.
///
/// Keyboard, relative pointer, pointer-axis, direct-touch, recognized gesture,
/// tablet-tool and tablet-pad events are normalized here. Device lifecycle,
/// absolute pointer motion and switch events still require their AureaOS
/// contracts and device-lineage handling. Touch coordinates are
/// normalized to unit coordinates while tablet-tool coordinates deliberately
/// retain out-of-bounds values reported by the hardware.
pub fn normalize_event(event: Event) -> Option<AureaInputEvent> {
    match event {
        LibinputEvent::Keyboard(KeyboardEvent::Key(event)) => Some(AureaInputEvent::KeyboardKey {
            timestamp: InputEventTimestampMicros(event.time_usec()),
            key_code: event.key(),
            state: match event.key_state() {
                KeyState::Pressed => InputButtonState::Pressed,
                KeyState::Released => InputButtonState::Released,
            },
        }),
        LibinputEvent::Pointer(PointerEvent::Motion(event)) => normalize_pointer_motion(event),
        LibinputEvent::Pointer(PointerEvent::Button(event)) => {
            Some(normalize_pointer_button(event))
        }
        LibinputEvent::Pointer(PointerEvent::ScrollWheel(event)) => {
            normalize_pointer_scroll_wheel(event)
        }
        LibinputEvent::Pointer(PointerEvent::ScrollFinger(event)) => {
            normalize_pointer_scroll(event, InputAxisSource::Finger)
        }
        LibinputEvent::Pointer(PointerEvent::ScrollContinuous(event)) => {
            normalize_pointer_scroll(event, InputAxisSource::Continuous)
        }
        LibinputEvent::Touch(event) => normalize_touch_event(event),
        LibinputEvent::Gesture(event) => normalize_gesture_event(event),
        LibinputEvent::Tablet(event) => normalize_tablet_event(event),
        LibinputEvent::TabletPad(event) => normalize_tablet_pad_event(event),
        _ => None,
    }
}

fn normalize_tablet_pad_event(event: TabletPadEvent) -> Option<AureaInputEvent> {
    match event {
        TabletPadEvent::Key(event) => Some(AureaInputEvent::TabletPad(InputTabletPadEvent::Key {
            timestamp: InputEventTimestampMicros(event.time_usec()),
            key_code: event.key(),
            state: match event.key_state() {
                KeyState::Pressed => InputButtonState::Pressed,
                KeyState::Released => InputButtonState::Released,
            },
        })),
        TabletPadEvent::Button(event) => {
            Some(AureaInputEvent::TabletPad(InputTabletPadEvent::Button {
                timestamp: InputEventTimestampMicros(event.time_usec()),
                button: event.button_number(),
                state: match event.button_state() {
                    ButtonState::Pressed => InputButtonState::Pressed,
                    ButtonState::Released => InputButtonState::Released,
                },
                mode: event.mode(),
            }))
        }
        TabletPadEvent::Ring(event) => {
            Some(AureaInputEvent::TabletPad(InputTabletPadEvent::Ring {
                timestamp: InputEventTimestampMicros(event.time_usec()),
                ring: event.number(),
                position_degrees: finite(event.position())?,
                source: match event.source() {
                    RingAxisSource::Finger => InputTabletPadAxisSource::Finger,
                    _ => InputTabletPadAxisSource::Unknown,
                },
                mode: event.mode(),
            }))
        }
        TabletPadEvent::Strip(event) => {
            Some(AureaInputEvent::TabletPad(InputTabletPadEvent::Strip {
                timestamp: InputEventTimestampMicros(event.time_usec()),
                strip: event.number(),
                position: finite(event.position())?,
                source: match event.source() {
                    StripAxisSource::Finger => InputTabletPadAxisSource::Finger,
                    _ => InputTabletPadAxisSource::Unknown,
                },
                mode: event.mode(),
            }))
        }
        _ => None,
    }
}

fn normalize_tablet_event(event: TabletToolEvent) -> Option<AureaInputEvent> {
    use aurea_desktop_api::input::InputTabletEventKind as Kind;

    match event {
        TabletToolEvent::Axis(event) => Some(tablet_sample(
            &event,
            Kind::Axis,
            (
                event.x_has_changed(),
                event.y_has_changed(),
                event.pressure_has_changed(),
                event.distance_has_changed(),
                event.tilt_x_has_changed(),
                event.tilt_y_has_changed(),
                event.rotation_has_changed(),
                event.slider_has_changed(),
                event.wheel_has_changed(),
            ),
            None,
        )),
        TabletToolEvent::Proximity(event) => {
            let kind = match event.proximity_state() {
                ProximityState::In => Kind::ProximityIn,
                ProximityState::Out => Kind::ProximityOut,
            };
            Some(tablet_sample(
                &event,
                kind,
                (true, true, true, true, true, true, true, true, true),
                None,
            ))
        }
        TabletToolEvent::Tip(event) => {
            let kind = match event.tip_state() {
                TipState::Down => Kind::TipDown,
                TipState::Up => Kind::TipUp,
            };
            Some(tablet_sample(
                &event,
                kind,
                (true, true, true, true, true, true, true, true, true),
                None,
            ))
        }
        TabletToolEvent::Button(event) => {
            let state = match event.button_state() {
                ButtonState::Pressed => InputButtonState::Pressed,
                ButtonState::Released => InputButtonState::Released,
            };
            Some(tablet_sample(
                &event,
                Kind::Button,
                (
                    false, false, false, false, false, false, false, false, false,
                ),
                Some((event.button(), state)),
            ))
        }
        _ => None,
    }
}

fn tablet_sample<T: TabletToolEventTrait>(
    event: &T,
    kind: aurea_desktop_api::input::InputTabletEventKind,
    changed: (bool, bool, bool, bool, bool, bool, bool, bool, bool),
    button: Option<(u32, InputButtonState)>,
) -> AureaInputEvent {
    use aurea_desktop_api::input::InputTabletToolType as ToolType;
    let tool = event.tool();
    let tool_type = match tool.tool_type() {
        Some(TabletToolType::Pen) => ToolType::Pen,
        Some(TabletToolType::Eraser) => ToolType::Eraser,
        Some(TabletToolType::Brush) => ToolType::Brush,
        Some(TabletToolType::Pencil) => ToolType::Pencil,
        Some(TabletToolType::Airbrush) => ToolType::Airbrush,
        Some(TabletToolType::Mouse) => ToolType::Mouse,
        Some(TabletToolType::Lens) => ToolType::Lens,
        _ => ToolType::Unknown,
    };
    let (x, y, p, d, tx, ty, r, s, w) = changed;
    AureaInputEvent::TabletTool {
        timestamp: InputEventTimestampMicros(event.time_usec()),
        kind,
        tool_serial: tool.serial(),
        tool_id: tool.tool_id(),
        // The pinned libinput Rust binding exposes the tool serial, but not
        // the separate hardware serial or Wacom hardware ID. Keep unavailable
        // metadata explicitly zero instead of fabricating it from tool.serial.
        hardware_serial: 0,
        hardware_id_wacom: 0,
        has_pressure: tool.has_pressure(),
        has_tilt: tool.has_tilt(),
        tool_type,
        x: x.then(|| finite(event.x_transformed(1))).flatten(),
        y: y.then(|| finite(event.y_transformed(1))).flatten(),
        pressure: p.then(|| finite(event.pressure())).flatten(),
        distance: d.then(|| finite(event.distance())).flatten(),
        tilt_x: tx.then(|| finite(event.tilt_x())).flatten(),
        tilt_y: ty.then(|| finite(event.tilt_y())).flatten(),
        rotation_degrees: r.then(|| finite(event.rotation())).flatten(),
        slider: s.then(|| finite(event.slider_position())).flatten(),
        wheel_delta_degrees: w.then(|| finite(event.wheel_delta())).flatten(),
        button_code: button.map(|value| value.0),
        button_state: button.map(|value| value.1),
    }
}

fn normalize_gesture_event(event: GestureEvent) -> Option<AureaInputEvent> {
    use aurea_desktop_api::input::{InputGestureKind, InputGesturePhase};

    let (kind, phase, timestamp, fingers, delta, scale, angle, cancelled) = match event {
        GestureEvent::Swipe(event) => match event {
            GestureSwipeEvent::Begin(event) => (
                InputGestureKind::Swipe,
                InputGesturePhase::Begin,
                event.time_usec(),
                event.finger_count(),
                None,
                None,
                None,
                None,
            ),
            GestureSwipeEvent::Update(event) => (
                InputGestureKind::Swipe,
                InputGesturePhase::Update,
                event.time_usec(),
                event.finger_count(),
                Some((event.dx(), event.dy())),
                None,
                None,
                None,
            ),
            GestureSwipeEvent::End(event) => (
                InputGestureKind::Swipe,
                InputGesturePhase::End,
                event.time_usec(),
                event.finger_count(),
                None,
                None,
                None,
                Some(event.cancelled()),
            ),
            _ => return None,
        },
        GestureEvent::Hold(event) => match event {
            GestureHoldEvent::Begin(event) => (
                InputGestureKind::Hold,
                InputGesturePhase::Begin,
                event.time_usec(),
                event.finger_count(),
                None,
                None,
                None,
                None,
            ),
            GestureHoldEvent::End(event) => (
                InputGestureKind::Hold,
                InputGesturePhase::End,
                event.time_usec(),
                event.finger_count(),
                None,
                None,
                None,
                Some(event.cancelled()),
            ),
            _ => return None,
        },
        GestureEvent::Pinch(event) => match event {
            GesturePinchEvent::Begin(event) => (
                InputGestureKind::Pinch,
                InputGesturePhase::Begin,
                event.time_usec(),
                event.finger_count(),
                None,
                Some(1.0),
                Some(0.0),
                None,
            ),
            GesturePinchEvent::Update(event) => (
                InputGestureKind::Pinch,
                InputGesturePhase::Update,
                event.time_usec(),
                event.finger_count(),
                Some((event.dx(), event.dy())),
                finite(event.scale()),
                finite(event.angle_delta()),
                None,
            ),
            GesturePinchEvent::End(event) => (
                InputGestureKind::Pinch,
                InputGesturePhase::End,
                event.time_usec(),
                event.finger_count(),
                None,
                None,
                None,
                Some(event.cancelled()),
            ),
            _ => return None,
        },
        _ => return None,
    };

    normalize_gesture_sample(GestureSample {
        kind,
        phase,
        timestamp,
        fingers,
        delta,
        scale,
        angle,
        cancelled,
    })
}

/// Builds a validated technology-independent gesture sample. Kept separate
/// from libinput event decoding so lifecycle semantics can be tested without
/// constructing provider-owned FFI event handles.
struct GestureSample {
    kind: aurea_desktop_api::input::InputGestureKind,
    phase: aurea_desktop_api::input::InputGesturePhase,
    timestamp: u64,
    fingers: i32,
    delta: Option<(f64, f64)>,
    scale: Option<f64>,
    angle: Option<f64>,
    cancelled: Option<bool>,
}

fn normalize_gesture_sample(sample: GestureSample) -> Option<AureaInputEvent> {
    use aurea_desktop_api::input::{InputEventTimestampMicros, InputGesturePhase};

    let GestureSample {
        kind,
        phase,
        timestamp,
        fingers,
        delta,
        scale,
        angle,
        cancelled,
    } = sample;

    // Gesture deltas are one two-dimensional sample. Reject the whole
    // sample if either coordinate is non-finite; partial motion is ambiguous.
    let (delta_x, delta_y) = match delta {
        Some((x, y)) => (Some(finite(x)?), Some(finite(y)?)),
        None => (None, None),
    };
    let scale = match scale {
        Some(value) => Some(finite(value).filter(|value| *value > 0.0)?),
        None => None,
    };
    let angle = match angle {
        Some(value) => Some(finite(value)?),
        None => None,
    };
    let fingers = positive_finger_count(fingers)?;

    // The provider exposes Hold Begin/End only. Reject any fabricated
    // Hold Update if a future adapter accidentally supplies one.
    if kind == aurea_desktop_api::input::InputGestureKind::Hold
        && phase == InputGesturePhase::Update
    {
        return None;
    }

    Some(AureaInputEvent::Gesture {
        timestamp: InputEventTimestampMicros(timestamp),
        kind,
        phase,
        fingers,
        delta_x,
        delta_y,
        scale,
        angle_delta_degrees: angle,
        cancelled,
    })
}

fn normalize_touch_event(event: TouchEvent) -> Option<AureaInputEvent> {
    match event {
        TouchEvent::Down(event) => Some(AureaInputEvent::TouchDown {
            timestamp: InputEventTimestampMicros(event.time_usec()),
            slot: event.seat_slot(),
            x: unit_coordinate(event.x_transformed(1))?,
            y: unit_coordinate(event.y_transformed(1))?,
        }),
        TouchEvent::Motion(event) => Some(AureaInputEvent::TouchMotion {
            timestamp: InputEventTimestampMicros(event.time_usec()),
            slot: event.seat_slot(),
            x: unit_coordinate(event.x_transformed(1))?,
            y: unit_coordinate(event.y_transformed(1))?,
        }),
        TouchEvent::Up(event) => Some(AureaInputEvent::TouchUp {
            timestamp: InputEventTimestampMicros(event.time_usec()),
            slot: event.seat_slot(),
        }),
        TouchEvent::Cancel(event) => Some(AureaInputEvent::TouchCancel {
            timestamp: InputEventTimestampMicros(event.time_usec()),
        }),
        TouchEvent::Frame(event) => Some(AureaInputEvent::TouchFrame {
            timestamp: InputEventTimestampMicros(event.time_usec()),
        }),
        _ => None,
    }
}

fn positive_finger_count<T>(fingers: T) -> Option<u32>
where
    T: TryInto<u32>,
{
    fingers.try_into().ok().filter(|count| *count > 0)
}

fn unit_coordinate(value: f64) -> Option<f64> {
    value.is_finite().then_some(value.clamp(0.0, 1.0))
}

fn normalize_pointer_motion(event: PointerMotionEvent) -> Option<AureaInputEvent> {
    let delta_x = finite(event.dx())?;
    let delta_y = finite(event.dy())?;
    let unaccelerated_delta_x = finite(event.dx_unaccelerated())?;
    let unaccelerated_delta_y = finite(event.dy_unaccelerated())?;

    Some(AureaInputEvent::PointerMotion {
        timestamp: InputEventTimestampMicros(event.time_usec()),
        delta_x,
        delta_y,
        unaccelerated_delta_x,
        unaccelerated_delta_y,
    })
}

fn normalize_pointer_button(event: PointerButtonEvent) -> AureaInputEvent {
    AureaInputEvent::PointerButton {
        timestamp: InputEventTimestampMicros(event.time_usec()),
        button_code: event.button(),
        state: match event.button_state() {
            ButtonState::Pressed => InputButtonState::Pressed,
            ButtonState::Released => InputButtonState::Released,
        },
    }
}

fn normalize_pointer_scroll_wheel(event: PointerScrollWheelEvent) -> Option<AureaInputEvent> {
    let horizontal_v120 = finite_i32(event.scroll_value_v120(Axis::Horizontal));
    let vertical_v120 = finite_i32(event.scroll_value_v120(Axis::Vertical));

    normalize_pointer_scroll_values(
        event.time_usec(),
        event.scroll_value(Axis::Horizontal),
        event.scroll_value(Axis::Vertical),
        horizontal_v120,
        vertical_v120,
        InputAxisSource::Wheel,
    )
}

fn normalize_pointer_scroll<T: PointerScrollEvent + PointerEventTrait>(
    event: T,
    source: InputAxisSource,
) -> Option<AureaInputEvent> {
    normalize_pointer_scroll_values(
        event.time_usec(),
        event.scroll_value(Axis::Horizontal),
        event.scroll_value(Axis::Vertical),
        None,
        None,
        source,
    )
}

fn normalize_pointer_scroll_values(
    timestamp: u64,
    horizontal: f64,
    vertical: f64,
    horizontal_v120: Option<i32>,
    vertical_v120: Option<i32>,
    source: InputAxisSource,
) -> Option<AureaInputEvent> {
    let horizontal = finite(horizontal);
    let vertical = finite(vertical);
    if horizontal.is_none()
        && vertical.is_none()
        && horizontal_v120.is_none()
        && vertical_v120.is_none()
    {
        return None;
    }

    Some(AureaInputEvent::PointerAxis {
        timestamp: InputEventTimestampMicros(timestamp),
        axis: PointerAxis {
            horizontal,
            vertical,
            horizontal_v120,
            vertical_v120,
            source,
            horizontal_direction: InputAxisDirection::Identical,
            vertical_direction: InputAxisDirection::Identical,
        },
    })
}

fn finite(value: f64) -> Option<f64> {
    value.is_finite().then_some(value)
}

/// Converts a provider's high-resolution wheel value without silently
/// saturating out-of-range samples during the floating-point to i32 cast.
fn finite_i32(value: f64) -> Option<i32> {
    let rounded = finite(value)?.round();
    // i32::MAX is not exactly representable as f64: casting it to f64
    // rounds up to 2^31, the first value outside the i32 range. Use that
    // rounded representation itself as the exclusive upper bound.
    let upper_exclusive = i32::MAX as f64;
    (rounded >= i32::MIN as f64 && rounded < upper_exclusive).then_some(rounded as i32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hold_gesture_normalization_preserves_begin_and_cancelled_end() {
        use aurea_desktop_api::input::{InputGestureKind as Kind, InputGesturePhase as Phase};

        let begin = normalize_gesture_sample(GestureSample {
            kind: Kind::Hold,
            phase: Phase::Begin,
            timestamp: 100,
            fingers: 3,
            delta: None,
            scale: None,
            angle: None,
            cancelled: None,
        })
        .expect("valid hold begin must be retained");
        assert!(matches!(
            begin,
            AureaInputEvent::Gesture {
                kind: Kind::Hold,
                phase: Phase::Begin,
                fingers: 3,
                delta_x: None,
                delta_y: None,
                scale: None,
                angle_delta_degrees: None,
                cancelled: None,
                ..
            }
        ));

        let end = normalize_gesture_sample(GestureSample {
            kind: Kind::Hold,
            phase: Phase::End,
            timestamp: 120,
            fingers: 3,
            delta: None,
            scale: None,
            angle: None,
            cancelled: Some(true),
        })
        .expect("cancelled hold end must be retained");
        assert!(matches!(
            end,
            AureaInputEvent::Gesture {
                kind: Kind::Hold,
                phase: Phase::End,
                cancelled: Some(true),
                ..
            }
        ));
    }

    #[test]
    fn hold_gesture_rejects_synthetic_updates_and_invalid_finger_counts() {
        use aurea_desktop_api::input::{InputGestureKind as Kind, InputGesturePhase as Phase};

        assert!(
            normalize_gesture_sample(GestureSample {
                kind: Kind::Hold,
                phase: Phase::Update,
                timestamp: 101,
                fingers: 3,
                delta: None,
                scale: None,
                angle: None,
                cancelled: None
            })
            .is_none()
        );
        assert!(
            normalize_gesture_sample(GestureSample {
                kind: Kind::Hold,
                phase: Phase::Begin,
                timestamp: 102,
                fingers: 0,
                delta: None,
                scale: None,
                angle: None,
                cancelled: None
            })
            .is_none()
        );
    }

    #[test]
    fn gesture_finger_count_rejects_zero_and_negative_provider_values() {
        assert_eq!(positive_finger_count(-1), None);
        assert_eq!(positive_finger_count(0), None);
        assert_eq!(positive_finger_count(1), Some(1));
        assert_eq!(positive_finger_count(5_i32), Some(5));
        assert_eq!(positive_finger_count(5_u32), Some(5));
    }

    #[test]
    fn normalized_unit_coordinates_reject_non_finite_values_and_clamp_edges() {
        assert_eq!(unit_coordinate(f64::NAN), None);
        assert_eq!(unit_coordinate(f64::INFINITY), None);
        assert_eq!(unit_coordinate(-0.25), Some(0.0));
        assert_eq!(unit_coordinate(1.25), Some(1.0));
        assert_eq!(unit_coordinate(0.375), Some(0.375));
    }

    #[test]
    fn high_resolution_wheel_values_reject_non_finite_and_out_of_range_samples() {
        assert_eq!(finite_i32(f64::NAN), None);
        assert_eq!(finite_i32(f64::INFINITY), None);
        assert_eq!(finite_i32(i32::MAX as f64), None);
        assert_eq!(finite_i32(i32::MAX as f64 + 4096.0), None);
        assert_eq!(finite_i32(i32::MIN as f64 - 4096.0), None);
        assert_eq!(finite_i32(i32::MIN as f64), Some(i32::MIN));
        assert_eq!(finite_i32(2_147_483_520.0), Some(2_147_483_520));
        assert_eq!(finite_i32(119.6), Some(120));
        assert_eq!(finite_i32(-119.6), Some(-120));
    }

    #[test]
    fn optional_numeric_samples_reject_non_finite_values() {
        assert_eq!(finite(f64::NAN), None);
        assert_eq!(finite(f64::NEG_INFINITY), None);
        assert_eq!(finite(12.5), Some(12.5));
    }

    #[test]
    fn pointer_axis_rejects_empty_samples_but_keeps_one_valid_axis() {
        assert!(
            normalize_pointer_scroll_values(
                10,
                f64::NAN,
                f64::INFINITY,
                None,
                None,
                InputAxisSource::Finger,
            )
            .is_none()
        );

        let event = normalize_pointer_scroll_values(
            11,
            f64::NAN,
            -2.5,
            None,
            None,
            InputAxisSource::Finger,
        )
        .expect("one valid axis must be retained");
        match event {
            AureaInputEvent::PointerAxis { axis, .. } => {
                assert_eq!(axis.horizontal, None);
                assert_eq!(axis.vertical, Some(-2.5));
            }
            _ => panic!("expected pointer axis"),
        }
    }

    #[test]
    fn pointer_axis_preserves_high_resolution_wheel_only_samples() {
        let event = normalize_pointer_scroll_values(
            12,
            f64::NAN,
            f64::INFINITY,
            Some(30),
            None,
            InputAxisSource::Wheel,
        )
        .expect("valid v120 data is sufficient for a scroll event");

        match event {
            AureaInputEvent::PointerAxis { axis, .. } => {
                assert_eq!(axis.horizontal, None);
                assert_eq!(axis.vertical, None);
                assert_eq!(axis.horizontal_v120, Some(30));
                assert_eq!(axis.vertical_v120, None);
            }
            _ => panic!("expected pointer axis"),
        }
    }

    #[test]
    fn gesture_delta_components_must_both_be_finite() {
        let invalid = Some((2.0_f64, f64::INFINITY));
        assert!(
            invalid
                .and_then(|(x, y)| Some((finite(x)?, finite(y)?)))
                .is_none()
        );
        let valid = Some((2.0_f64, -3.0_f64));
        assert_eq!(
            valid.and_then(|(x, y)| Some((finite(x)?, finite(y)?))),
            Some((2.0, -3.0))
        );
    }
}
