// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

//! Backend-neutral keyboard event semantics.
//!
//! Native evdev/XKB identifiers remain private to platform adapters. Physical
//! identity uses the HID Usage namespace only when a reliable mapping exists.

use crate::input::{InputButtonState, InputEventTimestampMicros};

/// Physical key identity in the USB HID Usage Tables namespace.
///
/// The pair identifies a usage, not a character or a layout-dependent symbol.
/// Adapters must use `None` rather than inventing a usage when mapping is
/// unavailable or ambiguous.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PhysicalKeyIdentity {
    pub usage_page: u16,
    pub usage: u16,
}

impl PhysicalKeyIdentity {
    pub const fn new(usage_page: u16, usage: u16) -> Option<Self> {
        if usage_page == 0 || usage == 0 {
            None
        } else {
            Some(Self { usage_page, usage })
        }
    }
}

/// Semantic meaning resolved by the active keyboard layout.
///
/// Character is only a scalar result; committed strings, compose sequences and
/// IME/preedit remain owned by Text Input services.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum KeyboardKeyMeaning {
    Escape,
    Enter,
    Tab,
    Backspace,
    Space,
    PrintScreen,
    ScrollLock,
    CapsLock,
    NumLock,
    Pause,
    ContextMenu,
    Compose,
    KanaMode,
    Insert,
    Delete,
    Home,
    End,
    PageUp,
    PageDown,
    ArrowUp,
    ArrowDown,
    ArrowLeft,
    ArrowRight,
    Function(u8),
    KeypadEnter,
    KeypadDecimal,
    KeypadDivide,
    KeypadMultiply,
    KeypadSubtract,
    KeypadAdd,
    KeypadEqual,
    KeypadDigit(u8),
    BrowserBack,
    BrowserForward,
    BrowserRefresh,
    BrowserStop,
    BrowserSearch,
    BrowserFavorites,
    BrowserHome,
    Calculator,
    Mail,
    Computer,
    BrightnessUp,
    BrightnessDown,
    KeyboardIlluminationToggle,
    KeyboardIlluminationUp,
    KeyboardIlluminationDown,
    MicrophoneMute,
    CameraPrivacy,
    Language(u8),
    VendorUsage { usage_page: u16, usage: u16 },
    Character(char),
    Media(KeyboardMediaKey),
    Power,
    Sleep,
    Wake,
}

/// Locale-independent media action produced by a keyboard key.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum KeyboardMediaKey {
    PlayPause,
    Stop,
    NextTrack,
    PreviousTrack,
    VolumeUp,
    VolumeDown,
    Mute,
}

/// Semantic modifier set for one XKB state component.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct KeyboardModifiers {
    pub shift: bool,
    pub control: bool,
    pub alt: bool,
    pub logo: bool,
    pub level3: bool,
    pub level5: bool,
    pub caps_lock: bool,
    pub num_lock: bool,
    pub scroll_lock: bool,
}

/// Modifier state split into depressed, latched and locked components.
///
/// `effective` is the resolved state used to interpret the current key. A
/// backend that cannot distinguish a component must leave its fields false
/// only when it knows the component is inactive; otherwise it must not publish
/// a fabricated snapshot.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct KeyboardModifierState {
    pub depressed: KeyboardModifiers,
    pub latched: KeyboardModifiers,
    pub locked: KeyboardModifiers,
    pub effective: KeyboardModifiers,
}

/// One normalized physical keyboard transition.
///
/// `repeat` is true only for a repeated press; it is always false on release.
/// Unknown physical identities and logical meanings are represented by `None`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct KeyboardEvent {
    pub timestamp: InputEventTimestampMicros,
    pub physical_key: Option<PhysicalKeyIdentity>,
    pub state: InputButtonState,
    pub repeat: bool,
    pub modifiers: KeyboardModifierState,
    pub meaning: Option<KeyboardKeyMeaning>,
}

impl KeyboardEvent {
    pub const fn is_repeat(self) -> bool {
        self.repeat && matches!(self.state, InputButtonState::Pressed)
    }
}
