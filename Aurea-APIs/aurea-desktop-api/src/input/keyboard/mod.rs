// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

//! Software-managed keyboard layout contracts.

mod device;
mod event;
mod identification_layout;
mod layout;
mod shortcuts;

pub use device::{
    KeyboardConnection, KeyboardDeviceProfile, KeyboardFeature, KeyboardFormFactor,
};

pub use event::{
    KeyboardEvent, KeyboardKeyMeaning, KeyboardMediaKey, KeyboardModifierState,
    KeyboardModifiers, PhysicalKeyIdentity,
};

pub use identification_layout::{
    KeyboardIdentificationDialogLayout, KeyboardIdentificationPresentation,
    KeyboardIdentificationRect,
};

pub use layout::{
    KeyboardGeometry, KeyboardGeometryDetector, KeyboardIdentificationOutcome,
    KeyboardIdentificationPosition, KeyboardIdentificationPrompt, KeyboardIdentificationState,
    KeyboardKeyObservation, KeyboardLayoutApplyResult, KeyboardLayoutChange,
    KeyboardLayoutDetection, KeyboardLayoutDetectionConfidence, KeyboardLayoutDetector,
    KeyboardLayoutError, KeyboardLayoutFamily, KeyboardLayoutHintSource, KeyboardLayoutId,
    KeyboardLayoutInfo, KeyboardLayoutManager, KeyboardLayoutSelection,
    KeyboardLayoutSettingsSnapshot, KeyboardLayoutSuggestion, PhysicalKeyboardInfo,
};

pub use shortcuts::{
    KeyboardShortcutBinding, KeyboardShortcutCategory, KeyboardShortcutDescriptor,
    KeyboardShortcutEditError, KeyboardShortcutId, KeyboardShortcutModifiers,
    KeyboardShortcutSettingsController, KeyboardShortcutSettingsSnapshot,
    default_keyboard_shortcut_catalogue,
};
