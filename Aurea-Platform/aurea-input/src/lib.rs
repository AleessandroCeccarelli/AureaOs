// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Input Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Hardware-neutral input services.
//!
//! This crate deliberately does not depend on legacy compositor backend, libinput, udev or
//! Wayland. Linux backends translate hardware events into Aurea contracts;
//! compositor adapters are responsible for protocol delivery.

mod absolute_device_outputs;
mod event_clock;
mod event_sequence;
mod identity;
mod keyboard_identification;
mod keyboard_layout;
mod keyboard_seat;
mod lifecycle;
mod mouse;
mod mouse_acceleration;
mod mouse_buttons;
mod mouse_scroll;
mod mouse_shake;
mod registry;
mod tablet;
mod touchpad;
mod touchpad_gestures;
mod touchscreen_calibration;
mod touchscreen_contacts;

pub use absolute_device_outputs::AbsoluteDeviceOutputMap;
pub use aurea_desktop_api::input::touchscreen::{
    TouchContactEnd, TouchContactId, TouchContactService, TouchContactUpdate,
};
pub use event_clock::InputEventClock;
pub use event_sequence::InputEventSequencer;
pub use identity::{BackendInstanceId, DeviceInstanceId, DeviceRuntimeKey};
pub use keyboard_identification::KeyboardIdentificationAssistant;
pub use keyboard_layout::KeyboardLayoutService;
pub use keyboard_seat::{KeyboardSeatKey, KeyboardSeatState, KeyboardTransition};
pub use lifecycle::{DeviceLifecycleManager, DeviceLifecycleTransition};
pub use mouse::MouseManager;
pub use mouse_acceleration::{
    MouseAccelerationCapabilities, MouseAccelerationManager, MouseAccelerationPlan,
    MouseAccelerationState,
};
pub use mouse_buttons::MouseButtonManager;
pub use mouse_scroll::{
    MouseScrollDirection, MouseScrollInput, MouseScrollManager, MouseScrollOutput,
};
pub use mouse_shake::{MouseMotionDelta, MouseShakeDetector, MouseShakeManager};
pub use registry::PointingDeviceService;
pub use tablet::{
    TabletAxisSample, TabletAxisUpdate, TabletInputManager, TabletPadManager,
    TabletPadReleaseState, TabletPadTransition, TabletPositionUpdate, TabletToolId,
    TabletToolMetadata, TabletToolSample, TabletToolTransition, TabletToolUpdate,
};
pub use touchpad::TouchpadManager;
pub use touchpad_gestures::{TouchpadGestureManager, TouchpadGestureManagerError};
pub use touchscreen_calibration::{
    TouchscreenCalibration, TouchscreenCalibrationError, TouchscreenCalibrationManager,
};
pub use touchscreen_contacts::TouchContactManager;
