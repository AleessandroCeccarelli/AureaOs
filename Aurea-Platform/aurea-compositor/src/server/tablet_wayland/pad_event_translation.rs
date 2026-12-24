// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Converts native tablet-pad input into protocol-independent tablet-v2
//! operations. Pad operations are deliberately not grouped into tool frames.

use aurea_desktop_api::input::{InputButtonState, InputTabletPadAxisSource};

use crate::server::tablet::NativeTabletEvent;

/// One tablet-v2 pad operation, retaining the hardware device identity.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum TabletPadWireEvent {
    Button {
        device: aurea_desktop_api::input::InputDeviceId,
        button: u32,
        state: u32,
        timestamp: u32,
        mode: u32,
    },
    Key {
        device: aurea_desktop_api::input::InputDeviceId,
        key: u32,
        state: u32,
        timestamp: u32,
    },
    Ring {
        device: aurea_desktop_api::input::InputDeviceId,
        ring: u32,
        source: u32,
        position_degrees: f64,
        timestamp: u32,
        mode: u32,
    },
    Strip {
        device: aurea_desktop_api::input::InputDeviceId,
        strip: u32,
        source: u32,
        position: f64,
        timestamp: u32,
        mode: u32,
    },
}

const fn wire_timestamp(timestamp_micros: u64) -> u32 {
    // Native pad events retain the input API's microsecond timestamps;
    // tablet-v2 expects wrapping 32-bit milliseconds.
    (timestamp_micros / 1_000) as u32
}

const fn wire_button_state(state: InputButtonState) -> u32 {
    match state {
        InputButtonState::Released => 0,
        InputButtonState::Pressed => 1,
    }
}

const fn wire_axis_source(source: InputTabletPadAxisSource) -> Option<u32> {
    match source {
        InputTabletPadAxisSource::Finger => Some(1),
        InputTabletPadAxisSource::Unknown => None,
    }
}

/// Translates only pad events, preserving their original order. Unknown axis
/// sources are omitted rather than advertised as a source the protocol cannot
/// represent. Pad events do not use tablet-tool frame events.
pub(crate) fn translate_pad_events(
    events: impl IntoIterator<Item = NativeTabletEvent>,
) -> Vec<TabletPadWireEvent> {
    events
        .into_iter()
        .filter_map(|event| match event {
            NativeTabletEvent::PadButton {
                device,
                timestamp,
                button,
                state,
                mode,
            } => Some(TabletPadWireEvent::Button {
                device,
                button,
                state: wire_button_state(state),
                timestamp: wire_timestamp(timestamp),
                mode,
            }),
            NativeTabletEvent::PadKey {
                device,
                timestamp,
                key_code,
                state,
            } => Some(TabletPadWireEvent::Key {
                device,
                key: key_code,
                state: wire_button_state(state),
                timestamp: wire_timestamp(timestamp),
            }),
            NativeTabletEvent::PadRing {
                device,
                timestamp,
                ring,
                position_degrees,
                source,
                mode,
            } => Some(TabletPadWireEvent::Ring {
                device,
                ring,
                source: wire_axis_source(source)?,
                position_degrees,
                timestamp: wire_timestamp(timestamp),
                mode,
            }),
            NativeTabletEvent::PadStrip {
                device,
                timestamp,
                strip,
                position,
                source,
                mode,
            } => Some(TabletPadWireEvent::Strip {
                device,
                strip,
                source: wire_axis_source(source)?,
                position,
                timestamp: wire_timestamp(timestamp),
                mode,
            }),
            _ => None,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use aurea_desktop_api::input::InputDeviceId;

    fn device() -> InputDeviceId {
        InputDeviceId(7)
    }

    #[test]
    fn translates_button_and_key_states_without_reordering() {
        let wire = translate_pad_events([
            NativeTabletEvent::PadButton {
                device: device(),
                timestamp: 10_000,
                button: 2,
                state: InputButtonState::Pressed,
                mode: 1,
            },
            NativeTabletEvent::PadKey {
                device: device(),
                timestamp: 11_000,
                key_code: 30,
                state: InputButtonState::Released,
            },
        ]);

        assert!(matches!(
            wire[0],
            TabletPadWireEvent::Button {
                button: 2,
                state: 1,
                timestamp: 10,
                mode: 1,
                ..
            }
        ));
        assert!(matches!(
            wire[1],
            TabletPadWireEvent::Key {
                key: 30,
                state: 0,
                timestamp: 11,
                ..
            }
        ));
    }

    #[test]
    fn translates_finger_ring_and_strip_sources() {
        let wire = translate_pad_events([
            NativeTabletEvent::PadRing {
                device: device(),
                timestamp: 20_000,
                ring: 0,
                position_degrees: 90.0,
                source: InputTabletPadAxisSource::Finger,
                mode: 2,
            },
            NativeTabletEvent::PadStrip {
                device: device(),
                timestamp: 21_000,
                strip: 1,
                position: 0.75,
                source: InputTabletPadAxisSource::Finger,
                mode: 3,
            },
        ]);

        assert!(matches!(
            wire[0],
            TabletPadWireEvent::Ring {
                ring: 0,
                source: 1,
                position_degrees: 90.0,
                mode: 2,
                ..
            }
        ));
        assert!(matches!(
            wire[1],
            TabletPadWireEvent::Strip {
                strip: 1,
                source: 1,
                position: 0.75,
                mode: 3,
                ..
            }
        ));
    }

    #[test]
    fn omits_unknown_axis_sources_instead_of_fabricating_wire_values() {
        let wire = translate_pad_events([
            NativeTabletEvent::PadRing {
                device: device(),
                timestamp: 1,
                ring: 0,
                position_degrees: 12.0,
                source: InputTabletPadAxisSource::Unknown,
                mode: 0,
            },
            NativeTabletEvent::PadStrip {
                device: device(),
                timestamp: 2,
                strip: 0,
                position: 0.5,
                source: InputTabletPadAxisSource::Finger,
                mode: 0,
            },
        ]);

        assert_eq!(wire.len(), 1);
        assert!(matches!(wire[0], TabletPadWireEvent::Strip { .. }));
    }

    #[test]
    fn pad_timestamps_use_wayland_u32_wrapping() {
        assert_eq!(wire_timestamp((u32::MAX as u64 + 9) * 1_000), 8);
    }

    #[test]
    fn ignores_pen_lifecycle_and_tool_events() {
        assert!(
            translate_pad_events([NativeTabletEvent::ToolRemoved {
                id: crate::server::tablet::NativeTabletToolId {
                    device: device(),
                    serial: 1,
                    tool_id: 1,
                },
            },])
            .is_empty()
        );
    }
}
