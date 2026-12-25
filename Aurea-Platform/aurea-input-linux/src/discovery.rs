// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Linux Input Backend
// Copyright (C) 2026 Alessandro Ceccarelli

//! Native libinput device discovery and technology-independent descriptors.

use std::{
    fs,
    path::{Path, PathBuf},
};

use aurea_desktop_api::input::{
    InputDeviceCapabilities, InputDeviceDescriptor, InputDeviceId, InputDeviceKind,
    StandardInputCapability, TabletModelMetadata, TouchpadCapabilities,
};
use input::{AccelProfile, ClickMethod, Device, DeviceCapability, ScrollMethod, SendEventsMode};
use sha2::{Digest, Sha256};

/// Stable, privacy-preserving identity for restoring a physical keyboard profile.
/// Runtime event IDs, display names and serial numbers are deliberately excluded.
pub fn keyboard_persistent_identity(device: &Device) -> Option<String> {
    let physical_path =
        udev::Device::from_subsystem_sysname("input".to_string(), device.sysname().to_string())
            .ok()
            .and_then(|udev_device| {
                udev_device
                    .property_value("ID_PATH")
                    .map(|value| value.to_string_lossy().into_owned())
            })
            .or_else(|| {
                let path = Path::new("/sys/class/input")
                    .join(device.sysname())
                    .join("device");
                let resolved = fs::canonicalize(path).ok()?;
                Some(resolved.parent()?.parent()?.to_string_lossy().into_owned())
            })?;

    Some(
        stable_hardware_identity_from_parts(
            device.id_vendor(),
            device.id_product(),
            physical_path.as_bytes(),
        )
        .replacen("libinput:", "keyboard:", 1),
    )
}

/// Stable identifier for one currently connected kernel input node.
pub fn id_for(device: &Device) -> InputDeviceId {
    InputDeviceId(stable_device_id(device.sysname()))
}

/// Resolve the real /dev/input node through udev, never from display-name guesses.
pub fn device_node_path(device: &Device) -> Option<PathBuf> {
    udev::Device::from_subsystem_sysname("input".to_string(), device.sysname().to_string())
        .ok()?
        .devnode()
        .map(Path::to_path_buf)
}

/// Whether the native libinput device exposes touchpad-specific controls.
pub(crate) fn is_touchpad(device: &Device) -> bool {
    let pointer = device.has_capability(DeviceCapability::Pointer);
    let direct = device.has_capability(DeviceCapability::Touch)
        || device.has_capability(DeviceCapability::TabletTool)
        || device.has_capability(DeviceCapability::TabletPad);
    pointer
        && !direct
        && (device.has_capability(DeviceCapability::Gesture)
            || device.config_tap_finger_count() > 0
            || device.config_dwt_is_available()
            || !device.config_scroll_methods().is_empty()
            || !device.config_click_methods().is_empty())
}

/// Describe a supported pointing device. The callback resolves optional
/// vendor/model metadata without making the generic Linux backend depend on libwacom.
pub fn describe(
    device: &Device,
    tablet_model: impl FnOnce(&Path) -> Option<TabletModelMetadata>,
) -> Option<InputDeviceDescriptor> {
    let keyboard = device.has_capability(DeviceCapability::Keyboard);
    let pointer = device.has_capability(DeviceCapability::Pointer);
    let touch = device.has_capability(DeviceCapability::Touch);
    let tablet_tool = device.has_capability(DeviceCapability::TabletTool);
    let tablet_pad = device.has_capability(DeviceCapability::TabletPad);
    let gesture = device.has_capability(DeviceCapability::Gesture);
    let tap_fingers = device.config_tap_finger_count();
    let dwt = device.config_dwt_is_available();
    let scroll_methods = device.config_scroll_methods();
    let click_methods = device.config_click_methods();

    let is_touchpad = pointer
        && !touch
        && !tablet_tool
        && !tablet_pad
        && (gesture
            || tap_fingers > 0
            || dwt
            || !scroll_methods.is_empty()
            || !click_methods.is_empty());
    let kind = if keyboard && (pointer || touch || tablet_tool || tablet_pad) {
        InputDeviceKind::Composite
    } else if keyboard {
        InputDeviceKind::Keyboard
    } else if tablet_tool {
        InputDeviceKind::Tablet
    } else if tablet_pad {
        InputDeviceKind::TabletPad
    } else if is_touchpad {
        InputDeviceKind::Touchpad
    } else if touch {
        InputDeviceKind::Touchscreen
    } else if pointer && !touch && tap_fingers == 0 && !dwt {
        InputDeviceKind::Mouse
    } else {
        return None;
    };

    let mut capabilities = Vec::new();
    if keyboard {
        capabilities.push(StandardInputCapability::Keyboard);
    }
    if pointer {
        capabilities.push(StandardInputCapability::PointerMotion);
        capabilities.push(StandardInputCapability::PointerButtons);
        if device.config_accel_is_available() {
            capabilities.push(StandardInputCapability::PointerAcceleration);
        }
        if device.pointer_has_button(0x112).unwrap_or(false) {
            capabilities.push(StandardInputCapability::PointerMiddleButton);
        }
        if (0x113..=0x11f).any(|code| device.pointer_has_button(code).unwrap_or(false)) {
            capabilities.push(StandardInputCapability::PointerSideButtons);
        }
    }
    if touch {
        capabilities.push(StandardInputCapability::Touch);
    }
    if gesture {
        capabilities.push(StandardInputCapability::Gestures);
    }

    let mut descriptor_capabilities = InputDeviceCapabilities::new(capabilities);
    if kind == InputDeviceKind::Touchpad {
        descriptor_capabilities =
            descriptor_capabilities.with_touchpad(touchpad_capabilities(device));
    }

    let tablet_model = if matches!(kind, InputDeviceKind::Tablet | InputDeviceKind::TabletPad) {
        device_node_path(device).and_then(|path| tablet_model(&path))
    } else {
        None
    };

    Some(InputDeviceDescriptor {
        id: id_for(device),
        name: device.name().to_string(),
        vendor_id: nonzero_id(device.id_vendor()),
        product_id: nonzero_id(device.id_product()),
        persistent_id: stable_hardware_identity(device),
        tablet_model,
        kind,
        capabilities: descriptor_capabilities,
    })
}

fn touchpad_capabilities(device: &Device) -> TouchpadCapabilities {
    let scroll = device.config_scroll_methods();
    let click = device.config_click_methods();
    let acceleration = device.config_accel_profiles();
    TouchpadCapabilities {
        max_tap_fingers: device.config_tap_finger_count(),
        tap_to_click: device.config_tap_finger_count() > 0,
        tap_and_drag: device.config_tap_finger_count() > 0,
        tap_drag_lock: device.config_tap_finger_count() > 0,
        tap_button_map_configurable: device.config_tap_finger_count() > 0,
        two_finger_scroll: scroll.contains(&ScrollMethod::TwoFinger),
        edge_scrolling: scroll.contains(&ScrollMethod::Edge),
        natural_scrolling: device.config_scroll_has_natural_scroll(),
        button_areas: click.contains(&ClickMethod::ButtonAreas),
        clickfinger: click.contains(&ClickMethod::Clickfinger),
        disable_while_typing: device.config_dwt_is_available(),
        disable_while_trackpointing: false,
        gestures: device.has_capability(DeviceCapability::Gesture),
        left_handed: device.config_left_handed_is_available(),
        middle_button_emulation: device.config_middle_emulation_is_available(),
        pointer_acceleration: device.config_accel_is_available(),
        flat_acceleration: acceleration.contains(&AccelProfile::Flat),
        adaptive_acceleration: acceleration.contains(&AccelProfile::Adaptive),
        disable_events: device
            .config_send_events_modes()
            .contains(SendEventsMode::DISABLED),
        disable_on_external_mouse: device
            .config_send_events_modes()
            .contains(SendEventsMode::DISABLED_ON_EXTERNAL_MOUSE),
    }
}

fn nonzero_id(value: u32) -> Option<u16> {
    (value != 0).then_some(value as u16)
}

fn stable_hardware_identity(device: &Device) -> Option<String> {
    let physical_path =
        udev::Device::from_subsystem_sysname("input".to_string(), device.sysname().to_string())
            .ok()
            .and_then(|udev_device| {
                udev_device
                    .property_value("ID_PATH")
                    .map(|v| v.to_string_lossy().into_owned())
            })
            .or_else(|| {
                let path = Path::new("/sys/class/input")
                    .join(device.sysname())
                    .join("device");
                let resolved = fs::canonicalize(path).ok()?;
                Some(resolved.parent()?.parent()?.to_string_lossy().into_owned())
            })?;
    Some(stable_hardware_identity_from_parts(
        device.id_vendor(),
        device.id_product(),
        physical_path.as_bytes(),
    ))
}

fn stable_hardware_identity_from_parts(vendor: u32, product: u32, physical_path: &[u8]) -> String {
    let mut digest = Sha256::new();
    digest.update(vendor.to_le_bytes());
    digest.update(product.to_le_bytes());
    digest.update(physical_path);
    let hash = digest.finalize();
    format!(
        "libinput:{vendor:04x}:{product:04x}:{}",
        hash.iter()
            .map(|byte| format!("{byte:02x}"))
            .collect::<String>()
    )
}

fn stable_device_id(value: &str) -> u64 {
    value.bytes().fold(0xcbf29ce484222325, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x100000001b3)
    })
}
