// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

//! Technology-independent input contracts shared by AureaOS components.

mod action;
mod desktop_pointer_behavior;
mod device;
mod event;
mod extension;
pub mod keyboard;
pub mod pen;
mod pen_controller;
pub mod pointer;
mod pointer_controller;
pub mod touchpad;
pub mod touchscreen;
mod touchpad_controller;
mod touchpad_gesture_controller;
mod touchpad_gestures;
mod touchscreen_controller;

pub use action::InputAction;
pub use desktop_pointer_behavior::{
    DesktopPointerBehaviorCommand, DesktopPointerBehaviorController,
    DesktopPointerBehaviorSettings, desktop_pointer_behavior_channel,
};
pub use device::{
    BackendInstanceId, DeviceInstanceId, DeviceRuntimeKey, InputDeviceCapabilities,
    InputDeviceDescriptor, InputDeviceEvent, InputDeviceId, InputDeviceKind, InputDeviceProvider,
    StandardInputCapability, TabletModelMetadata, TouchpadCapabilities,
};
pub use event::{
    InputAxisDirection, InputAxisSource, InputButtonState, InputEvent, InputEventEnvelope,
    InputEventSequence, InputEventTimestampMicros, InputGestureKind, InputGesturePhase,
    InputTabletEventKind, InputTabletPadAxisSource, InputTabletPadEvent, InputTabletToolType,
    PointerAxis,
};
pub use extension::{ExtensionCapability, ExtensionPermission, PeripheralExtensionDescriptor};
pub use pen::{PenButtonAction, PenPressureCurve, PenSettings, PenSettingsError};
pub use pen_controller::{PenSettingsCommand, PenSettingsController, pen_settings_channel};
pub use pointer::{
    PointerAccelerationProfile, PointerButton, PointerButtonAction, PointerButtonMapping,
    PointerSettings, PointerSettingsError, PointerSettingsProvider,
};
pub use pointer_controller::{
    PointerSettingsCommand, PointerSettingsController, pointer_settings_channel,
};
pub use touchpad::{
    TouchpadAccelerationProfile, TouchpadApplyReport, TouchpadClickMethod, TouchpadSendEventsMode,
    TouchpadSettingStatus, TouchpadSettings, TouchpadTapButtonMap,
};
pub use touchpad_controller::{
    TouchpadSettingsCommand, TouchpadSettingsController, touchpad_settings_channel,
};
pub use touchpad_gesture_controller::{
    TouchpadGestureProfileCommand, TouchpadGestureProfileController,
    touchpad_gesture_profile_channel,
};
pub use touchpad_gestures::{GestureProfile, GestureProfileError};
pub use touchscreen_controller::{TouchscreenCommand, TouchscreenController, touchscreen_channel};
