// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Device Lighting
// Copyright (C) 2026 Alessandro Ceccarelli

//! Device identity and positively observed lighting capabilities.

/// Opaque AureaOS identity for one discovered lighting endpoint.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct DeviceLightingId(pub u64);

/// Broad hardware category; independent from vendor and transport.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LightingDeviceKind {
    Keyboard,
    Mouse,
    Headset,
    Controller,
    Mousepad,
    LightStrip,
    Other,
}

/// A capability confirmed by a descriptor or an authorized provider.
///
/// Missing capabilities mean "not reported", not necessarily "unsupported".
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LightingCapability {
    BrightnessControl,
    PowerControl,
    SingleColor,
    Rgb,
    PerKeyRgb,
    MultiZoneRgb,
    StaticColor,
    BuiltInEffects,
    CustomEffects,
    HardwareProfiles,
    AmbientLightSync,
    AutomaticBrightness,
    BatteryAwareLighting,
}

/// Logical lighting zone. A provider maps it to the device's real controls.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum LightingZone {
    WholeDevice,
    Key(u16),
    Region(u16),
    Named(String),
}

/// 8-bit sRGB channel values. Color-space conversion belongs to the provider.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct RgbColor {
    pub red: u8,
    pub green: u8,
    pub blue: u8,
}

impl RgbColor {
    pub const fn new(red: u8, green: u8, blue: u8) -> Self {
        Self { red, green, blue }
    }
}

/// Verified description of a lighting endpoint.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LightingDeviceProfile {
    pub id: DeviceLightingId,
    pub kind: LightingDeviceKind,
    pub display_name: String,
    pub capabilities: Vec<LightingCapability>,
    pub zones: Vec<LightingZone>,
}

impl LightingDeviceProfile {
    pub fn supports(&self, capability: LightingCapability) -> bool {
        self.capabilities.contains(&capability)
    }
}
