// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

//! Software-managed keyboard layout contracts.

mod layout;
mod shortcuts;
mod identification_layout;

pub use identification_layout::{
    KeyboardIdentificationDialogLayout, KeyboardIdentificationPresentation,
    KeyboardIdentificationRect,
};

pub use layout::{
    KeyboardIdentificationOutcome, KeyboardIdentificationPosition, KeyboardIdentificationPrompt,
    KeyboardGeometryDetector, KeyboardIdentificationState, KeyboardGeometry, KeyboardKeyObservation,
    KeyboardLayoutApplyResult, KeyboardLayoutChange, KeyboardLayoutDetection,
    KeyboardLayoutDetectionConfidence, KeyboardLayoutDetector, KeyboardLayoutError, KeyboardLayoutHintSource, KeyboardLayoutId, KeyboardLayoutInfo,
    KeyboardLayoutFamily, KeyboardLayoutManager, KeyboardLayoutSelection, KeyboardLayoutSettingsSnapshot,
    KeyboardLayoutSuggestion, PhysicalKeyboardInfo,
};

pub use shortcuts::{
    default_keyboard_shortcut_catalogue,
    KeyboardShortcutBinding, KeyboardShortcutCategory, KeyboardShortcutDescriptor,
    KeyboardShortcutEditError, KeyboardShortcutId, KeyboardShortcutModifiers,
    KeyboardShortcutSettingsController, KeyboardShortcutSettingsSnapshot,
};

