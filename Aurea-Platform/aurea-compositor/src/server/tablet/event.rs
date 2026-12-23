// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Ordered tablet and tablet-pad events owned by AureaOS.

use aurea_desktop_api::input::{
    InputButtonState, InputDeviceId, InputTabletPadAxisSource,
};
use aurea_input::TabletToolMetadata;

use super::NativeTabletToolId;

/// Ordered events emitted by AureaOS tablet protocol state.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum NativeTabletEvent {
    ToolRegistered { id: NativeTabletToolId, metadata: TabletToolMetadata },
    ProximityIn { id: NativeTabletToolId },
    ProximityOut { id: NativeTabletToolId },
    Motion { id: NativeTabletToolId, x: Option<f64>, y: Option<f64> },
    Pressure { id: NativeTabletToolId, value: f64 },
    Distance { id: NativeTabletToolId, value: f64 },
    Tilt { id: NativeTabletToolId, x: f64, y: f64 },
    Rotation { id: NativeTabletToolId, degrees: f64 },
    Slider { id: NativeTabletToolId, value: f64 },
    Wheel { id: NativeTabletToolId, degrees: f64, discrete: f64 },
    Tip { id: NativeTabletToolId, pressed: bool },
    Button { id: NativeTabletToolId, button: u32, state: InputButtonState },
    PadButton { device: InputDeviceId, timestamp: u64, button: u32, state: InputButtonState, mode: u32 },
    PadKey { device: InputDeviceId, timestamp: u64, key_code: u32, state: InputButtonState },
    PadRing { device: InputDeviceId, timestamp: u64, ring: u32, position_degrees: f64, source: InputTabletPadAxisSource, mode: u32 },
    PadStrip { device: InputDeviceId, timestamp: u64, strip: u32, position: f64, source: InputTabletPadAxisSource, mode: u32 },
    ToolRemoved { id: NativeTabletToolId },
}

