// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

//! Hardware-neutral keyboard form-factor and verified feature descriptions.

/// Physical keyboard family, independent of its vendor or connection method.
///
/// This is descriptive metadata, not a capability claim. Unknown is valid
/// when the physical arrangement cannot be established reliably.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum KeyboardFormFactor {
    BuiltIn,
    Compact,
    TenKeyless,
    FullSize,
    Ergonomic,
    Split,
    NumericKeypad,
    Unknown,
}

/// Connection path observed by the platform.
///
/// A USB receiver may expose its attached wireless keyboard as a USB HID
/// device; adapters must report the path they can prove and must not infer
/// Bluetooth or a proprietary radio protocol from the keyboard's name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum KeyboardConnection {
    Integrated,
    Usb,
    Bluetooth,
    WirelessReceiver,
    Virtual,
    Unknown,
}

/// Optional keyboard feature confirmed by a live descriptor or authorized
/// provider. Absence from the list means "not confirmed", not necessarily
/// "physically absent".
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum KeyboardFeature {
    NumericKeypad,
    FunctionRow,
    ConsumerMediaControls,
    DedicatedMediaKeys,
    ProgrammableKeys,
    MacroKeys,
    LanguageSwitchKeys,
    Backlight,
    PerKeyBacklight,
    AdjustableBacklight,
    AmbientLightSensor,
    ProximitySensor,
    BatteryReporting,
    MultiHostSwitching,
    FunctionLock,
    DictationKey,
    EmojiKey,
    MicrophoneMuteKey,
    CameraPrivacyKey,
    VendorDefinedControls,
}

/// Verified descriptive profile for one physical keyboard.
///
/// Product/vendor IDs may help identify a model but never grant features.
/// Features are positive observations, not assumptions derived from model
/// names. The profile contains no serial number or raw keystroke history.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyboardDeviceProfile {
    pub form_factor: KeyboardFormFactor,
    pub connection: KeyboardConnection,
    pub geometry: super::KeyboardGeometry,
    pub features: Vec<KeyboardFeature>,
}

impl KeyboardDeviceProfile {
    pub fn new(
        form_factor: KeyboardFormFactor,
        connection: KeyboardConnection,
        geometry: super::KeyboardGeometry,
        features: impl IntoIterator<Item = KeyboardFeature>,
    ) -> Self {
        let mut unique = Vec::new();
        for feature in features {
            if !unique.contains(&feature) {
                unique.push(feature);
            }
        }
        Self {
            form_factor,
            connection,
            geometry,
            features: unique,
        }
    }

    pub fn supports(&self, feature: KeyboardFeature) -> bool {
        self.features.contains(&feature)
    }
}
