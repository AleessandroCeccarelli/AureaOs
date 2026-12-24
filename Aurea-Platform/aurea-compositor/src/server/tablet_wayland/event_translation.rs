// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Converts ordered native pen events into tablet-v2 wire operations.
//! Resource lookup and actual Wayland sends remain the responsibility of the
//! compositor-owned protocol dispatcher.

use aurea_desktop_api::input::InputButtonState;

use crate::server::tablet::{NativeTabletEvent, NativeTabletToolId};

/// One protocol operation for a published tablet tool.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum TabletToolWireEvent {
    ProximityIn {
        id: NativeTabletToolId,
    },
    ProximityOut {
        id: NativeTabletToolId,
    },
    Motion {
        id: NativeTabletToolId,
        x: f64,
        y: f64,
    },
    Pressure {
        id: NativeTabletToolId,
        value: f64,
    },
    Distance {
        id: NativeTabletToolId,
        value: f64,
    },
    Tilt {
        id: NativeTabletToolId,
        x: f64,
        y: f64,
    },
    Rotation {
        id: NativeTabletToolId,
        degrees: f64,
    },
    Slider {
        id: NativeTabletToolId,
        value: f64,
    },
    Wheel {
        id: NativeTabletToolId,
        degrees: f64,
        clicks: f64,
    },
    TipDown {
        id: NativeTabletToolId,
    },
    TipUp {
        id: NativeTabletToolId,
    },
    Button {
        id: NativeTabletToolId,
        button: u32,
        pressed: bool,
    },
    Frame {
        id: NativeTabletToolId,
        timestamp: u32,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct FrameKey {
    id: NativeTabletToolId,
    timestamp: u64,
}

fn wayland_timestamp(timestamp_ms: u64) -> u32 {
    // tablet-v2 carries a wrapping 32-bit millisecond timestamp.
    timestamp_ms as u32
}

/// Translates tool events while preserving order and grouping each contiguous
/// tool/timestamp sample into exactly one tablet-v2 frame.
pub(crate) fn translate_tool_events(
    events: impl IntoIterator<Item = NativeTabletEvent>,
) -> Vec<TabletToolWireEvent> {
    let mut translated = Vec::new();
    let mut frame: Option<FrameKey> = None;

    for event in events {
        let framed = match event {
            NativeTabletEvent::Motion {
                id,
                timestamp,
                x,
                y,
            } => {
                let (Some(x), Some(y)) = (x, y) else { continue };
                Some((
                    FrameKey { id, timestamp },
                    TabletToolWireEvent::Motion { id, x, y },
                ))
            }
            NativeTabletEvent::Pressure {
                id,
                timestamp,
                value,
            } => Some((
                FrameKey { id, timestamp },
                TabletToolWireEvent::Pressure { id, value },
            )),
            NativeTabletEvent::Distance {
                id,
                timestamp,
                value,
            } => Some((
                FrameKey { id, timestamp },
                TabletToolWireEvent::Distance { id, value },
            )),
            NativeTabletEvent::Tilt {
                id,
                timestamp,
                x,
                y,
            } => Some((
                FrameKey { id, timestamp },
                TabletToolWireEvent::Tilt { id, x, y },
            )),
            NativeTabletEvent::Rotation {
                id,
                timestamp,
                degrees,
            } => Some((
                FrameKey { id, timestamp },
                TabletToolWireEvent::Rotation { id, degrees },
            )),
            NativeTabletEvent::Slider {
                id,
                timestamp,
                value,
            } => Some((
                FrameKey { id, timestamp },
                TabletToolWireEvent::Slider { id, value },
            )),
            NativeTabletEvent::Wheel {
                id,
                timestamp,
                degrees,
                discrete,
            } => Some((
                FrameKey { id, timestamp },
                TabletToolWireEvent::Wheel {
                    id,
                    degrees,
                    clicks: discrete,
                },
            )),
            NativeTabletEvent::Tip {
                id,
                timestamp,
                pressed,
            } => Some((
                FrameKey { id, timestamp },
                if pressed {
                    TabletToolWireEvent::TipDown { id }
                } else {
                    TabletToolWireEvent::TipUp { id }
                },
            )),
            NativeTabletEvent::Button {
                id,
                timestamp,
                button,
                state,
            } => Some((
                FrameKey { id, timestamp },
                TabletToolWireEvent::Button {
                    id,
                    button,
                    pressed: state == InputButtonState::Pressed,
                },
            )),
            NativeTabletEvent::ProximityIn { id, .. } => {
                flush_frame(&mut frame, &mut translated);
                translated.push(TabletToolWireEvent::ProximityIn { id });
                None
            }
            NativeTabletEvent::ProximityOut { id, .. } => {
                flush_frame(&mut frame, &mut translated);
                translated.push(TabletToolWireEvent::ProximityOut { id });
                None
            }
            NativeTabletEvent::ToolRegistered { .. }
            | NativeTabletEvent::ToolRemoved { .. }
            | NativeTabletEvent::PadButton { .. }
            | NativeTabletEvent::PadKey { .. }
            | NativeTabletEvent::PadRing { .. }
            | NativeTabletEvent::PadStrip { .. } => None,
        };

        if let Some((key, operation)) = framed {
            if frame.is_some_and(|active| active != key) {
                flush_frame(&mut frame, &mut translated);
            }
            frame = Some(key);
            translated.push(operation);
        }
    }

    flush_frame(&mut frame, &mut translated);
    translated
}

fn flush_frame(frame: &mut Option<FrameKey>, translated: &mut Vec<TabletToolWireEvent>) {
    if let Some(frame) = frame.take() {
        translated.push(TabletToolWireEvent::Frame {
            id: frame.id,
            timestamp: wayland_timestamp(frame.timestamp),
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use aurea_desktop_api::input::{InputButtonState, InputDeviceId};

    fn id(device: u64) -> NativeTabletToolId {
        NativeTabletToolId {
            device: InputDeviceId(device),
            serial: 10,
            tool_id: 2,
        }
    }

    #[test]
    fn groups_axis_and_tip_operations_into_one_frame_per_tool_timestamp() {
        let tool = id(1);
        let wire = translate_tool_events([
            NativeTabletEvent::Motion {
                id: tool,
                timestamp: 100,
                x: Some(4.0),
                y: Some(8.0),
            },
            NativeTabletEvent::Pressure {
                id: tool,
                timestamp: 100,
                value: 0.5,
            },
            NativeTabletEvent::Tip {
                id: tool,
                timestamp: 100,
                pressed: true,
            },
            NativeTabletEvent::Motion {
                id: tool,
                timestamp: 101,
                x: Some(5.0),
                y: Some(9.0),
            },
        ]);

        assert!(matches!(
            wire[0],
            TabletToolWireEvent::Motion { x: 4.0, y: 8.0, .. }
        ));
        assert!(matches!(
            wire[1],
            TabletToolWireEvent::Pressure { value: 0.5, .. }
        ));
        assert!(matches!(wire[2], TabletToolWireEvent::TipDown { .. }));
        assert!(matches!(
            wire[3],
            TabletToolWireEvent::Frame { timestamp: 100, .. }
        ));
        assert!(matches!(
            wire[4],
            TabletToolWireEvent::Motion { x: 5.0, y: 9.0, .. }
        ));
        assert!(matches!(
            wire[5],
            TabletToolWireEvent::Frame { timestamp: 101, .. }
        ));
    }

    #[test]
    fn proximity_boundaries_flush_pending_frame_without_reordering() {
        let tool = id(2);
        let wire = translate_tool_events([
            NativeTabletEvent::ProximityIn {
                id: tool,
                timestamp: 1,
            },
            NativeTabletEvent::Button {
                id: tool,
                timestamp: 2,
                button: 3,
                state: InputButtonState::Pressed,
            },
            NativeTabletEvent::ProximityOut {
                id: tool,
                timestamp: 3,
            },
        ]);

        assert!(matches!(wire[0], TabletToolWireEvent::ProximityIn { .. }));
        assert!(matches!(
            wire[1],
            TabletToolWireEvent::Button {
                pressed: true,
                button: 3,
                ..
            }
        ));
        assert!(matches!(
            wire[2],
            TabletToolWireEvent::Frame { timestamp: 2, .. }
        ));
        assert!(matches!(wire[3], TabletToolWireEvent::ProximityOut { .. }));
    }

    #[test]
    fn frame_timestamp_uses_wayland_wrapping_u32_milliseconds() {
        assert_eq!(wayland_timestamp(u32::MAX as u64 + 7), 6);
    }
}
