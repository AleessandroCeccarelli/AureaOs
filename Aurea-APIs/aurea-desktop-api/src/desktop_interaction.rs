// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

//! Semantic interactions exchanged between the compositor and desktop shell.
//!
//! This module is a public facade. Domain contracts live in focused modules;
//! channel orchestration is kept separate from presentation state.

mod bluetooth;
mod clipboard_history;
mod channel;
mod emoji_picker;
mod input_method;
mod interaction;
mod locale;
mod panel;
mod permission;
mod power;
mod selection;
mod settings;

#[cfg(test)]
#[path = "../tests/unit/desktop_interaction.rs"]
mod tests;

pub use crate::power::{PowerAction, PowerRequestState};
pub use clipboard_history::{
    ClipboardHistoryController, ClipboardHistoryPresentation,
    ClipboardHistoryPresentationEntry, ClipboardHistorySettingsAction, CLIPBOARD_HISTORY_PAGE_SIZE, MAX_CLIPBOARD_HISTORY_PRESENTATION_ENTRIES,
};
pub use bluetooth::{
    BluetoothAdapterPresentation, BluetoothDevicePresentation, BluetoothPairingPresentationKind,
    BluetoothServiceAccess, BluetoothSettingsAction, BluetoothSettingsController,
    BluetoothSettingsPresentation,
};
pub use channel::{
    DesktopInteractionReceiver, DesktopInteractionSender, desktop_interaction_channel,
};
pub use emoji_picker::{EmojiPickerRecentsController, EmojiPickerSearchController};
pub use input_method::{InputMethodAvailability, InputMethodAvailabilityController};
pub use interaction::DesktopInteraction;
pub use locale::{ActiveLocaleController, LocalePreferenceController, LocalePreferenceStatus};
pub use panel::DesktopPanelKind;
pub use permission::{PermissionConsentController, PermissionConsentPresentation};
pub use power::{PowerConfirmationController, PowerConfirmationPresentation};
pub use selection::DesktopSelectionController;
pub use settings::{DesktopPosition, SettingsSection};
