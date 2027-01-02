// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

//! Semantic interactions exchanged between the compositor and desktop shell.
//!
//! This module is a public facade. Domain contracts live in focused modules;
//! channel orchestration is kept separate from presentation state.

mod bluetooth;
mod channel;
pub mod clipboard_history_layout;
mod clipboard_history_panel;
mod emoji_picker;
mod hardware_keys;
mod interaction;
mod locale;
mod notification_center;
pub mod notification_center_layout;
mod notification_settings;
pub mod notification_settings_layout;
pub mod notification_toast_layout;
pub mod notification_toast_motion;
mod notification_toasts;
pub mod osd;
mod panel;
mod permission;
mod power;
mod quick_sliders;
pub mod quick_sliders_layout;
mod quick_tiles;
pub mod quick_tiles_layout;
mod selection;
mod shield_settings_page;
pub mod shield_settings_page_layout;
mod settings;
pub mod settings_sidebar_layout;
mod settings_text_field;

#[cfg(test)]
#[path = "../tests/unit/desktop_interaction.rs"]
mod tests;

#[cfg(test)]
#[path = "../tests/unit/clipboard_history_panel_tests.rs"]
mod clipboard_history_panel_tests;

#[cfg(test)]
#[path = "../tests/unit/hardware_keys_tests.rs"]
mod hardware_keys_tests;
#[cfg(test)]
#[path = "../tests/unit/notification_center_tests.rs"]
mod notification_center_tests;
#[cfg(test)]
#[path = "../tests/unit/notification_settings_tests.rs"]
mod notification_settings_tests;
#[cfg(test)]
#[path = "../tests/unit/notification_toast_motion_tests.rs"]
mod notification_toast_motion_tests;
#[cfg(test)]
#[path = "../tests/unit/notification_toast_tests.rs"]
mod notification_toast_tests;
#[cfg(test)]
#[path = "../tests/unit/quick_sliders_layout_tests.rs"]
mod quick_sliders_layout_tests;
#[cfg(test)]
#[path = "../tests/unit/quick_sliders_tests.rs"]
mod quick_sliders_tests;
#[cfg(test)]
#[path = "../tests/unit/quick_tiles_tests.rs"]
mod quick_tiles_tests;
#[cfg(test)]
#[path = "../tests/unit/settings_text_field_tests.rs"]
mod settings_text_field_tests;

#[cfg(test)]
#[path = "../tests/unit/osd_tests.rs"]
mod osd_tests;

pub use crate::power::{PowerAction, PowerRequestState};
pub use bluetooth::{
    BluetoothAdapterPresentation, BluetoothDevicePresentation, BluetoothPairingPresentationKind,
    BluetoothServiceAccess, BluetoothSettingsAction, BluetoothSettingsController,
    BluetoothSettingsPresentation,
};
pub use channel::{
    DesktopInteractionReceiver, DesktopInteractionSender, desktop_interaction_channel,
};
pub use clipboard_history_panel::{
    CLIPBOARD_PANEL_MAX_ENTRIES, CLIPBOARD_PANEL_PREVIEW_CHARS, CLIPBOARD_PANEL_SEARCH_CHARS,
    ClipboardHistoryPanelController, ClipboardHistoryPanelEntry, ClipboardHistoryPanelRequest,
    ClipboardHistoryPanelSnapshot, ClipboardPanelHighlight,
};
pub use emoji_picker::{EmojiPickerRecentsController, EmojiPickerSearchController};
pub use hardware_keys::{HardwareKey, HardwareKeyController};
pub use interaction::DesktopInteraction;
pub use locale::{ActiveLocaleController, LocalePreferenceController, LocalePreferenceStatus};
pub use notification_center::{
    CENTER_MAX_ENTRIES, CENTER_SCROLL_PIXELS_PER_ROW, CenterRequest, CenterSnapshot,
    NotificationCenterController,
};
pub use notification_settings::{
    NotificationSettingsController, NotificationSettingsRequest, NotificationSettingsSnapshot,
    PushAppEntry, SETTINGS_MAX_PUSH_APPS,
};
pub use notification_toasts::{
    NotificationToastController, TOAST_APP_NAME_CHARS, TOAST_BODY_CHARS, TOAST_MAX_ENTRIES,
    TOAST_TITLE_CHARS, ToastEntry, ToastHover, ToastRequest, ToastSnapshot,
};
pub use osd::{OSD_FADE_FOR, OSD_VISIBLE_FOR, OsdController, OsdEvent, OsdKind, OsdSnapshot};
pub use panel::DesktopPanelKind;
pub use permission::{PermissionConsentController, PermissionConsentPresentation};
pub use power::{PowerConfirmationController, PowerConfirmationPresentation};
pub use quick_sliders::{
    QuickSlider, QuickSliderRequest, QuickSliderState, QuickSlidersController, QuickSlidersSnapshot,
};
pub use quick_tiles::{
    QuickTile, QuickTileRequest, QuickTileState, QuickTilesController, QuickTilesSnapshot,
};
pub use selection::DesktopSelectionController;
pub use shield_settings_page::{
    ShieldSettingsPageController, ShieldSettingsPageError, ShieldSettingsPageOperation,
    ShieldSettingsPageRequest, ShieldSettingsPageRequestStatus, ShieldSettingsPageSnapshot,
};
pub use settings::{DesktopPosition, SettingsSection};
pub use settings_text_field::{
    SETTINGS_TEXT_FIELD_MAX_CHARS, SettingsField, SettingsTextFieldController,
};
