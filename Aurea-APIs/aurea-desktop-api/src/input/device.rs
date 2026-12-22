// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

//! Technology-independent input-device identity and capability descriptions.

use std::sync::mpsc::Receiver;

use super::TouchpadApplyReport;

/// Session-scoped identifier assigned by the AureaOS input-device discovery layer.
///
/// The current libinput backend derives it from the kernel input sysname. It is
/// deterministic for that sysname, but is not a persistent hardware identity.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct InputDeviceId(pub u64);

/// Identifies one initialized backend instance within an AureaOS Input runtime.
///
/// The value is runtime-scoped and must never be persisted as hardware identity.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct BackendInstanceId(pub u64);

/// Runtime device key scoped to the backend instance that discovered it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct DeviceRuntimeKey {
    pub backend: BackendInstanceId,
    pub device_id: u64,
}

impl DeviceRuntimeKey {
    pub const fn new(backend: BackendInstanceId, device_id: u64) -> Self {
        Self { backend, device_id }
    }
}

/// A runtime device key plus its monotonically increasing connection generation.
///
/// Events from an older generation are stale after disconnect/reconnect.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct DeviceInstanceId {
    pub key: DeviceRuntimeKey,
    pub generation: u64,
}

impl DeviceInstanceId {
    pub const fn new(key: DeviceRuntimeKey, generation: u64) -> Self {
        Self { key, generation }
    }
}

/// Broad class of input hardware.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum InputDeviceKind {
    Keyboard,
    Mouse,
    Touchpad,
    Tablet,
    TabletPad,
    Touchscreen,
    Composite,
}

/// Standard behavior actually exposed by a connected device.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StandardInputCapability {
    Keyboard,
    ConsumerControls,
    PointerMotion,
    PointerButtons,
    PointerAcceleration,
    PointerMiddleButton,
    PointerSideButtons,
    VerticalScroll,
    HorizontalScroll,
    HighResolutionScroll,
    Touch,
    Gestures,
    PenPressure,
    PenTilt,
    PenDistance,
    PenRotation,
    PenEraser,
    PenButtons,
    TabletPadButtons,
    TabletPadRings,
    TabletPadStrips,
    KeyboardBacklight,
    BatteryStatus,
}

/// Detailed configuration capabilities exposed by one touchpad through libinput.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TouchpadCapabilities {
    pub max_tap_fingers: u32,
    pub tap_to_click: bool,
    pub tap_and_drag: bool,
    pub tap_drag_lock: bool,
    pub tap_button_map_configurable: bool,
    pub two_finger_scroll: bool,
    pub edge_scrolling: bool,
    pub natural_scrolling: bool,
    pub button_areas: bool,
    pub clickfinger: bool,
    pub disable_while_typing: bool,
    pub disable_while_trackpointing: bool,
    pub gestures: bool,
    pub left_handed: bool,
    pub middle_button_emulation: bool,
    pub pointer_acceleration: bool,
    pub flat_acceleration: bool,
    pub adaptive_acceleration: bool,
    pub disable_events: bool,
    pub disable_on_external_mouse: bool,
}

/// Snapshot of capabilities discovered from descriptors and supported interfaces.
///
/// This is not a prediction based on a product name or vendor identifier.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct InputDeviceCapabilities {
    capabilities: Vec<StandardInputCapability>,
    touchpad: Option<TouchpadCapabilities>,
}

impl InputDeviceCapabilities {
    /// Creates a capability set from verified device capabilities.
    pub fn new(capabilities: impl IntoIterator<Item = StandardInputCapability>) -> Self {
        let mut values = Vec::new();
        for capability in capabilities {
            if !values.contains(&capability) {
                values.push(capability);
            }
        }
        Self {
            capabilities: values,
            touchpad: None,
        }
    }

    /// Adds one capability confirmed by a live backend observation.
    pub fn with_capability(mut self, capability: StandardInputCapability) -> Self {
        if !self.capabilities.contains(&capability) {
            self.capabilities.push(capability);
        }
        self
    }

    /// Attaches detailed touchpad capabilities to this snapshot.
    pub fn with_touchpad(mut self, capabilities: TouchpadCapabilities) -> Self {
        self.touchpad = Some(capabilities);
        self
    }

    /// Returns detailed touchpad capabilities, if this is a touchpad.
    pub fn touchpad(&self) -> Option<&TouchpadCapabilities> {
        self.touchpad.as_ref()
    }

    /// Returns true only for a capability discovered on this device.
    pub fn supports(&self, capability: StandardInputCapability) -> bool {
        self.capabilities.contains(&capability)
    }

    /// Iterates over the capabilities discovered for this device.
    pub fn iter(&self) -> impl Iterator<Item = StandardInputCapability> + '_ {
        self.capabilities.iter().copied()
    }
}

/// Read-only model facts supplied by the Linux tablet model database.
///
/// These fields describe the model and never grant live input capabilities.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TabletModelMetadata {
    pub model_name: Option<String>,
    pub width_mm: Option<u32>,
    pub height_mm: Option<u32>,
    pub button_count: Option<u32>,
    pub key_count: Option<u32>,
    pub ring_count: Option<u32>,
    pub strip_count: Option<u32>,
    pub dial_count: Option<u32>,
    pub has_stylus: Option<bool>,
    pub has_touch: Option<bool>,
    pub reversible: Option<bool>,
}

/// Public, non-sensitive description of a discovered input device.
///
/// Serial numbers and raw event streams are deliberately excluded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InputDeviceDescriptor {
    pub id: InputDeviceId,
    pub kind: InputDeviceKind,
    pub name: String,
    pub vendor_id: Option<u16>,
    pub product_id: Option<u16>,
    /// Stable, privacy-preserving physical identity for persistent preferences.
    /// This is absent when the backend cannot establish a reliable identity.
    pub persistent_id: Option<String>,
    /// Optional model-database facts; not a source of live capabilities.
    pub tablet_model: Option<TabletModelMetadata>,
    pub capabilities: InputDeviceCapabilities,
}

/// Lifecycle changes visible to trusted device-management clients.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InputDeviceEvent {
    Connected(InputDeviceDescriptor),
    Disconnected(InputDeviceId),
    CapabilitiesChanged(InputDeviceDescriptor),
    TouchpadConfigurationChanged(InputDeviceId, TouchpadApplyReport),
}

/// Read-only inventory contract for system settings and trusted desktop services.
pub trait InputDeviceProvider: Send + Sync {
    fn devices(&self) -> Vec<InputDeviceDescriptor>;
    fn device(&self, id: InputDeviceId) -> Option<InputDeviceDescriptor>;
    /// Returns the latest hardware-specific touchpad configuration result.
    fn touchpad_report(&self, _id: InputDeviceId) -> Option<TouchpadApplyReport> {
        None
    }
    fn subscribe(&self) -> Receiver<InputDeviceEvent>;
    /// Atomically captures the current inventory and starts a change stream.
    ///
    /// Implementations must register the receiver while holding the same
    /// synchronization boundary used to mutate the inventory. This prevents
    /// a device connect/disconnect from being lost between an initial
    /// `devices()` snapshot and a later `subscribe()` call.
    fn snapshot_and_subscribe(&self) -> (Vec<InputDeviceDescriptor>, Receiver<InputDeviceEvent>);
}

#[cfg(test)]
#[path = "../../tests/unit/input/device_tests.rs"]
mod tests;
