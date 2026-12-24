// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

//! Compositor-to-Shell interaction channel and shared projections.

use super::*;
use std::sync::mpsc::{self, Receiver, SendError, Sender, TryRecvError};

/// Sends semantic interactions from the compositor to the shell.
#[derive(Clone)]
pub struct DesktopInteractionSender {
    sender: Sender<DesktopInteraction>,
    selection: DesktopSelectionController,
    context_menu_open: std::sync::Arc<std::sync::atomic::AtomicBool>,
    context_menu_position: std::sync::Arc<std::sync::RwLock<Option<DesktopPosition>>>,
    active_panel: std::sync::Arc<std::sync::RwLock<Option<DesktopPanelKind>>>,
    settings_section: std::sync::Arc<std::sync::RwLock<SettingsSection>>,
    power_confirmation: PowerConfirmationController,
    permission_consent: PermissionConsentController,
    locale_preference: LocalePreferenceController,
    active_locale: ActiveLocaleController,
    emoji_picker_search: EmojiPickerSearchController,
    emoji_picker_recents: EmojiPickerRecentsController,
    clipboard_history_panel: ClipboardHistoryPanelController,
    notification_toasts: NotificationToastController,
    notification_settings: NotificationSettingsController,
    settings_text_field: SettingsTextFieldController,
    quick_tiles: QuickTilesController,
    quick_sliders: QuickSlidersController,
    hardware_keys: HardwareKeyController,
    notification_center: NotificationCenterController,
    osd: OsdController,
    input_method_availability: InputMethodAvailabilityController,
    bluetooth_settings: BluetoothSettingsController,
    secret_input: crate::credential_interaction::SecretInputController,
    application_menus: crate::desktop::ApplicationMenuBarController,
    keyboard_shortcuts: crate::input::keyboard::KeyboardShortcutSettingsController,
}

impl DesktopInteractionSender {
    /// Returns the session-wide configurable global keyboard shortcut controller.
    pub fn keyboard_shortcut_settings_controller(
        &self,
    ) -> crate::input::keyboard::KeyboardShortcutSettingsController {
        self.keyboard_shortcuts.clone()
    }

    /// Returns the shared Shell-to-compositor application menu publication endpoint.
    pub fn application_menu_controller(&self) -> crate::desktop::ApplicationMenuBarController {
        self.application_menus.clone()
    }

    /// Returns the shared secure credential-input controller.
    pub fn secret_input_controller(&self) -> crate::credential_interaction::SecretInputController {
        self.secret_input.clone()
    }

    /// Returns the shared Bluetooth Settings snapshot controller.
    pub fn bluetooth_settings_controller(&self) -> BluetoothSettingsController {
        self.bluetooth_settings.clone()
    }

    /// Returns the shared input-method availability projection for compositor reads.
    pub fn input_method_availability_controller(&self) -> InputMethodAvailabilityController {
        self.input_method_availability.clone()
    }

    /// Requests an interface language change using its canonical BCP 47 tag.
    ///
    /// The Shell validates and persists the tag. This is the integration point
    /// used by the future System Settings language picker.
    pub fn set_locale(
        &self,
        language_tag: impl Into<String>,
    ) -> Result<(), SendError<DesktopInteraction>> {
        let language_tag = language_tag.into();
        self.locale_preference.mark_pending(language_tag.clone());
        let result = self.send(DesktopInteraction::SetLocale {
            language_tag: language_tag.clone(),
        });
        if result.is_err() {
            self.locale_preference.complete(
                language_tag,
                Err("The AureaOS Shell is not available".to_owned()),
            );
        }
        result
    }

    /// Returns the latest language preference request status.
    pub fn locale_preference_status(&self) -> LocalePreferenceStatus {
        self.locale_preference.snapshot()
    }

    /// Returns the shared active interface locale projection.
    pub fn active_locale_controller(&self) -> ActiveLocaleController {
        self.active_locale.clone()
    }

    /// Mirrors the Shell's authoritative selected category into compositor frames.
    pub fn set_settings_section(&self, section: SettingsSection) {
        *self
            .settings_section
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = section;
    }

    /// Returns the shared locale preference status controller.
    pub fn locale_preference_controller(&self) -> LocalePreferenceController {
        self.locale_preference.clone()
    }

    /// Returns the shared desktop selection projection.
    pub fn selection_controller(&self) -> DesktopSelectionController {
        self.selection.clone()
    }

    /// Returns the currently selected Settings section for compositor rendering.
    pub fn settings_section(&self) -> SettingsSection {
        *self
            .settings_section
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Opens the unified System Settings surface at a requested section.
    pub fn open_settings_section(
        &self,
        section: SettingsSection,
    ) -> Result<(), SendError<DesktopInteraction>> {
        self.send(DesktopInteraction::OpenSettingsSection { section })
    }

    /// Returns whether the desktop context menu is currently requested.
    pub fn context_menu_is_open(&self) -> bool {
        self.context_menu_open
            .load(std::sync::atomic::Ordering::Acquire)
    }

    /// Returns the shared application permission-consent projection.
    pub fn permission_consent_controller(&self) -> PermissionConsentController {
        self.permission_consent.clone()
    }

    /// Returns the current application permission request for frame capture.
    pub fn permission_consent(&self) -> Option<PermissionConsentPresentation> {
        self.permission_consent.snapshot()
    }

    /// Returns the shared power-confirmation projection.
    pub fn power_confirmation_controller(&self) -> PowerConfirmationController {
        self.power_confirmation.clone()
    }

    /// Returns the latest power-confirmation snapshot.
    pub fn power_confirmation(&self) -> Option<PowerConfirmationPresentation> {
        self.power_confirmation.snapshot()
    }

    /// Returns the shared Emoji Picker search controller.
    pub fn emoji_picker_search_controller(&self) -> EmojiPickerSearchController {
        self.emoji_picker_search.clone()
    }

    /// Returns the shared clipboard-history flyout controller.
    pub fn clipboard_history_panel_controller(&self) -> ClipboardHistoryPanelController {
        self.clipboard_history_panel.clone()
    }

    /// Returns the shared notification-toast controller.
    pub fn notification_toast_controller(&self) -> NotificationToastController {
        self.notification_toasts.clone()
    }

    pub fn notification_settings_controller(&self) -> NotificationSettingsController {
        self.notification_settings.clone()
    }

    pub fn settings_text_field_controller(&self) -> SettingsTextFieldController {
        self.settings_text_field.clone()
    }

    pub fn quick_tiles_controller(&self) -> QuickTilesController {
        self.quick_tiles.clone()
    }

    pub fn quick_sliders_controller(&self) -> QuickSlidersController {
        self.quick_sliders.clone()
    }

    pub fn hardware_key_controller(&self) -> HardwareKeyController {
        self.hardware_keys.clone()
    }

    pub fn notification_center_controller(&self) -> NotificationCenterController {
        self.notification_center.clone()
    }

    /// Returns the shared system OSD controller.
    pub fn osd_controller(&self) -> OsdController {
        self.osd.clone()
    }

    /// Returns the shared recent-emoji projection.
    pub fn emoji_picker_recents_controller(&self) -> EmojiPickerRecentsController {
        self.emoji_picker_recents.clone()
    }

    /// Returns the active panel kind as an owned frame-safe snapshot.
    pub fn active_panel(&self) -> Option<DesktopPanelKind> {
        *self
            .active_panel
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Returns the global logical anchor of the currently open desktop menu.
    pub fn context_menu_position(&self) -> Option<DesktopPosition> {
        *self
            .context_menu_position
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Sends one completed desktop interaction.
    pub fn send(
        &self,
        interaction: DesktopInteraction,
    ) -> Result<(), SendError<DesktopInteraction>> {
        let selection = match &interaction {
            DesktopInteraction::DesktopItemSelected { id } => Some(Some(id.clone())),
            DesktopInteraction::DesktopSelectionCleared => Some(None),
            _ => None,
        };
        let result = self.sender.send(interaction.clone());
        if result.is_ok() {
            match interaction {
                DesktopInteraction::ShowOverview => {
                    *self
                        .active_panel
                        .write()
                        .unwrap_or_else(std::sync::PoisonError::into_inner) =
                        Some(DesktopPanelKind::Overview);
                    *self
                        .context_menu_position
                        .write()
                        .unwrap_or_else(std::sync::PoisonError::into_inner) = None;
                    self.context_menu_open
                        .store(false, std::sync::atomic::Ordering::Release);
                }
                DesktopInteraction::ShowAppExpose => {
                    *self
                        .active_panel
                        .write()
                        .unwrap_or_else(std::sync::PoisonError::into_inner) =
                        Some(DesktopPanelKind::AppExpose);
                    *self
                        .context_menu_position
                        .write()
                        .unwrap_or_else(std::sync::PoisonError::into_inner) = None;
                    self.context_menu_open
                        .store(false, std::sync::atomic::Ordering::Release);
                }
                DesktopInteraction::OpenRunDialog => {
                    *self
                        .active_panel
                        .write()
                        .unwrap_or_else(std::sync::PoisonError::into_inner) =
                        Some(DesktopPanelKind::RunDialog);
                    *self
                        .context_menu_position
                        .write()
                        .unwrap_or_else(std::sync::PoisonError::into_inner) = None;
                    self.context_menu_open
                        .store(false, std::sync::atomic::Ordering::Release);
                }
                DesktopInteraction::OpenSystemSettings => {
                    *self
                        .active_panel
                        .write()
                        .unwrap_or_else(std::sync::PoisonError::into_inner) =
                        Some(DesktopPanelKind::SystemSettings);
                    *self
                        .context_menu_position
                        .write()
                        .unwrap_or_else(std::sync::PoisonError::into_inner) = None;
                    self.context_menu_open
                        .store(false, std::sync::atomic::Ordering::Release);
                }
                DesktopInteraction::OpenSettingsSection { section } => {
                    *self
                        .settings_section
                        .write()
                        .unwrap_or_else(std::sync::PoisonError::into_inner) = section;
                    *self
                        .active_panel
                        .write()
                        .unwrap_or_else(std::sync::PoisonError::into_inner) =
                        Some(DesktopPanelKind::SystemSettings);
                    *self
                        .context_menu_position
                        .write()
                        .unwrap_or_else(std::sync::PoisonError::into_inner) = None;
                    self.context_menu_open
                        .store(false, std::sync::atomic::Ordering::Release);
                }
                DesktopInteraction::PowerActionRequested { .. } => {
                    *self
                        .active_panel
                        .write()
                        .unwrap_or_else(std::sync::PoisonError::into_inner) =
                        Some(DesktopPanelKind::PowerConfirmation);
                    *self
                        .context_menu_position
                        .write()
                        .unwrap_or_else(std::sync::PoisonError::into_inner) = None;
                    self.context_menu_open
                        .store(false, std::sync::atomic::Ordering::Release);
                }
                DesktopInteraction::CancelPowerRequest => {
                    *self
                        .active_panel
                        .write()
                        .unwrap_or_else(std::sync::PoisonError::into_inner) = None;
                    *self
                        .context_menu_position
                        .write()
                        .unwrap_or_else(std::sync::PoisonError::into_inner) = None;
                    self.context_menu_open
                        .store(false, std::sync::atomic::Ordering::Release);
                }
                DesktopInteraction::ToggleDockQuickSettings => {
                    let mut panel = self
                        .active_panel
                        .write()
                        .unwrap_or_else(std::sync::PoisonError::into_inner);
                    *panel = if *panel == Some(DesktopPanelKind::DockQuickSettings) {
                        None
                    } else {
                        Some(DesktopPanelKind::DockQuickSettings)
                    };
                    *self
                        .context_menu_position
                        .write()
                        .unwrap_or_else(std::sync::PoisonError::into_inner) = None;
                    self.context_menu_open
                        .store(false, std::sync::atomic::Ordering::Release);
                }
                DesktopInteraction::ToggleEmojiPicker => {
                    let mut panel = self
                        .active_panel
                        .write()
                        .unwrap_or_else(std::sync::PoisonError::into_inner);
                    *panel = if *panel == Some(DesktopPanelKind::EmojiPicker) {
                        None
                    } else {
                        Some(DesktopPanelKind::EmojiPicker)
                    };
                    self.emoji_picker_search.clear();
                    *self
                        .context_menu_position
                        .write()
                        .unwrap_or_else(std::sync::PoisonError::into_inner) = None;
                    self.context_menu_open
                        .store(false, std::sync::atomic::Ordering::Release);
                }
                DesktopInteraction::CommitInputText { .. } => {
                    self.emoji_picker_search.reset_selection();
                }
                DesktopInteraction::ShowSnapLayouts => {
                    *self
                        .active_panel
                        .write()
                        .unwrap_or_else(std::sync::PoisonError::into_inner) =
                        Some(DesktopPanelKind::SnapLayouts);
                    *self
                        .context_menu_position
                        .write()
                        .unwrap_or_else(std::sync::PoisonError::into_inner) = None;
                    self.context_menu_open
                        .store(false, std::sync::atomic::Ordering::Release);
                }
                DesktopInteraction::ShowContextMenu { position } => {
                    *self
                        .active_panel
                        .write()
                        .unwrap_or_else(std::sync::PoisonError::into_inner) =
                        Some(DesktopPanelKind::ContextMenu);
                    *self
                        .context_menu_position
                        .write()
                        .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(position);
                    self.context_menu_open
                        .store(true, std::sync::atomic::Ordering::Release);
                }
                DesktopInteraction::DismissActivePanel
                | DesktopInteraction::DismissContextMenu
                | DesktopInteraction::ContextMenuCommandSelected { .. } => {
                    *self
                        .context_menu_position
                        .write()
                        .unwrap_or_else(std::sync::PoisonError::into_inner) = None;
                    self.context_menu_open
                        .store(false, std::sync::atomic::Ordering::Release);
                    *self
                        .active_panel
                        .write()
                        .unwrap_or_else(std::sync::PoisonError::into_inner) = None;
                }
                _ => {}
            }
        }
        if result.is_ok()
            && let Some(selection) = selection
        {
            self.selection.set_selected_item(selection);
        }
        result
    }
}

/// Receives semantic interactions on the shell thread.
pub struct DesktopInteractionReceiver {
    receiver: Receiver<DesktopInteraction>,
    selection: DesktopSelectionController,
    power_confirmation: PowerConfirmationController,
    permission_consent: PermissionConsentController,
    locale_preference: LocalePreferenceController,
    active_locale: ActiveLocaleController,
    settings_section: std::sync::Arc<std::sync::RwLock<SettingsSection>>,
    active_panel: std::sync::Arc<std::sync::RwLock<Option<DesktopPanelKind>>>,
    emoji_picker_recents: EmojiPickerRecentsController,
    clipboard_history_panel: ClipboardHistoryPanelController,
    notification_toasts: NotificationToastController,
    notification_settings: NotificationSettingsController,
    settings_text_field: SettingsTextFieldController,
    quick_tiles: QuickTilesController,
    quick_sliders: QuickSlidersController,
    hardware_keys: HardwareKeyController,
    notification_center: NotificationCenterController,
    osd: OsdController,
    input_method_availability: InputMethodAvailabilityController,
    bluetooth_settings: BluetoothSettingsController,
    secret_input: crate::credential_interaction::SecretInputController,
    keyboard_shortcuts: crate::input::keyboard::KeyboardShortcutSettingsController,
}

impl DesktopInteractionReceiver {
    /// Returns the Shell endpoint for editing the session-wide global shortcuts.
    pub fn keyboard_shortcut_settings_controller(
        &self,
    ) -> crate::input::keyboard::KeyboardShortcutSettingsController {
        self.keyboard_shortcuts.clone()
    }

    /// Returns the Shell endpoint for the transient secure credential surface.
    pub fn secret_input_controller(&self) -> crate::credential_interaction::SecretInputController {
        self.secret_input.clone()
    }

    /// Returns the Shell-owned Bluetooth Settings publication endpoint.
    pub fn bluetooth_settings_controller(&self) -> BluetoothSettingsController {
        self.bluetooth_settings.clone()
    }

    /// Returns the shared active interface locale projection.
    pub fn active_locale_controller(&self) -> ActiveLocaleController {
        self.active_locale.clone()
    }

    /// Returns the shared locale preference status controller.
    pub fn locale_preference_controller(&self) -> LocalePreferenceController {
        self.locale_preference.clone()
    }

    /// Returns the shared desktop selection projection.
    pub fn selection_controller(&self) -> DesktopSelectionController {
        self.selection.clone()
    }

    /// Returns the shared Shell-to-compositor permission-consent projection.
    pub fn permission_consent_controller(&self) -> PermissionConsentController {
        self.permission_consent.clone()
    }

    /// Returns the shared Shell-to-compositor power projection.
    pub fn power_confirmation_controller(&self) -> PowerConfirmationController {
        self.power_confirmation.clone()
    }

    /// Returns the shared clipboard-history flyout controller.
    pub fn clipboard_history_panel_controller(&self) -> ClipboardHistoryPanelController {
        self.clipboard_history_panel.clone()
    }

    /// Returns the shared notification-toast controller.
    pub fn notification_toast_controller(&self) -> NotificationToastController {
        self.notification_toasts.clone()
    }

    pub fn notification_settings_controller(&self) -> NotificationSettingsController {
        self.notification_settings.clone()
    }

    pub fn settings_text_field_controller(&self) -> SettingsTextFieldController {
        self.settings_text_field.clone()
    }

    pub fn quick_tiles_controller(&self) -> QuickTilesController {
        self.quick_tiles.clone()
    }

    pub fn quick_sliders_controller(&self) -> QuickSlidersController {
        self.quick_sliders.clone()
    }

    pub fn hardware_key_controller(&self) -> HardwareKeyController {
        self.hardware_keys.clone()
    }

    pub fn notification_center_controller(&self) -> NotificationCenterController {
        self.notification_center.clone()
    }

    /// Returns the shared system OSD controller.
    pub fn osd_controller(&self) -> OsdController {
        self.osd.clone()
    }

    /// Returns the shared recent-emoji projection for Shell publication.
    pub fn emoji_picker_recents_controller(&self) -> EmojiPickerRecentsController {
        self.emoji_picker_recents.clone()
    }

    /// Returns the shared input-method availability projection for Shell publication.
    pub fn input_method_availability_controller(&self) -> InputMethodAvailabilityController {
        self.input_method_availability.clone()
    }

    /// Publishes the Shell's authoritative Settings section to compositor frames.
    pub fn set_settings_section(&self, section: SettingsSection) {
        *self
            .settings_section
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = section;
    }

    /// Publishes the Shell's authoritative transient panel to compositor frames.
    pub fn set_active_panel(&self, panel: Option<DesktopPanelKind>) {
        *self
            .active_panel
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = panel;
    }

    /// Receives the next interaction without blocking.
    pub fn try_recv(&self) -> Result<DesktopInteraction, TryRecvError> {
        self.receiver.try_recv()
    }
}

/// Creates the compositor-to-shell interaction channel.
pub fn desktop_interaction_channel() -> (DesktopInteractionSender, DesktopInteractionReceiver) {
    let (sender, receiver) = mpsc::channel();
    let selection = DesktopSelectionController::default();
    let context_menu_open = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let context_menu_position = std::sync::Arc::new(std::sync::RwLock::new(None));
    let active_panel = std::sync::Arc::new(std::sync::RwLock::new(None));
    let settings_section = std::sync::Arc::new(std::sync::RwLock::new(SettingsSection::General));
    let power_confirmation = PowerConfirmationController::default();
    let permission_consent = PermissionConsentController::default();
    let locale_preference = LocalePreferenceController::default();
    let active_locale = ActiveLocaleController::default();
    let emoji_picker_search = EmojiPickerSearchController::default();
    let emoji_picker_recents = EmojiPickerRecentsController::default();
    let clipboard_history_panel = ClipboardHistoryPanelController::default();
    let notification_toasts = NotificationToastController::default();
    let notification_settings = NotificationSettingsController::default();
    let settings_text_field = SettingsTextFieldController::default();
    let quick_tiles = QuickTilesController::default();
    let quick_sliders = QuickSlidersController::default();
    let hardware_keys = HardwareKeyController::default();
    let notification_center = NotificationCenterController::default();
    let osd = OsdController::default();
    let input_method_availability = InputMethodAvailabilityController::default();
    let bluetooth_settings = BluetoothSettingsController::default();
    let secret_input = crate::credential_interaction::SecretInputController::default();
    let application_menus = crate::desktop::ApplicationMenuBarController::new();
    let keyboard_shortcuts = crate::input::keyboard::KeyboardShortcutSettingsController::default();
    keyboard_shortcuts
        .publish_catalogue(crate::input::keyboard::default_keyboard_shortcut_catalogue());
    (
        DesktopInteractionSender {
            sender,
            selection: selection.clone(),
            context_menu_open: context_menu_open.clone(),
            context_menu_position: context_menu_position.clone(),
            active_panel: active_panel.clone(),
            settings_section: settings_section.clone(),
            power_confirmation: power_confirmation.clone(),
            permission_consent: permission_consent.clone(),
            locale_preference: locale_preference.clone(),
            active_locale: active_locale.clone(),
            emoji_picker_search,
            emoji_picker_recents: emoji_picker_recents.clone(),
            clipboard_history_panel: clipboard_history_panel.clone(),
            notification_toasts: notification_toasts.clone(),
            notification_settings: notification_settings.clone(),
            settings_text_field: settings_text_field.clone(),
            quick_tiles: quick_tiles.clone(),
            quick_sliders: quick_sliders.clone(),
            hardware_keys: hardware_keys.clone(),
            notification_center: notification_center.clone(),
            osd: osd.clone(),
            input_method_availability: input_method_availability.clone(),
            bluetooth_settings: bluetooth_settings.clone(),
            secret_input: secret_input.clone(),
            application_menus,
            keyboard_shortcuts: keyboard_shortcuts.clone(),
        },
        DesktopInteractionReceiver {
            receiver,
            selection,
            power_confirmation,
            permission_consent,
            locale_preference,
            active_locale,
            settings_section,
            active_panel: active_panel.clone(),
            emoji_picker_recents,
            clipboard_history_panel,
            notification_toasts,
            notification_settings,
            settings_text_field,
            quick_tiles,
            quick_sliders,
            hardware_keys,
            notification_center,
            osd,
            input_method_availability,
            bluetooth_settings,
            secret_input,
            keyboard_shortcuts,
        },
    )
}

#[cfg(test)]
mod keyboard_shortcut_channel_tests {
    use super::*;
    use crate::input::keyboard::{
        KeyboardShortcutBinding, KeyboardShortcutId, KeyboardShortcutModifiers,
    };

    #[test]
    fn shell_and_compositor_share_one_live_shortcut_registry() {
        let (sender, receiver) = desktop_interaction_channel();
        let shell = receiver.keyboard_shortcut_settings_controller();
        let compositor = sender.keyboard_shortcut_settings_controller();
        let id = KeyboardShortcutId::new("windows.quick-settings").unwrap();

        shell
            .set_binding(
                &id,
                KeyboardShortcutBinding::new(
                    0x71,
                    KeyboardShortcutModifiers {
                        super_key: true,
                        ..Default::default()
                    },
                )
                .unwrap(),
            )
            .unwrap();

        assert_eq!(
            compositor
                .snapshot()
                .shortcuts
                .iter()
                .find(|shortcut| shortcut.id == id)
                .and_then(|shortcut| shortcut.current_binding)
                .map(|binding| binding.keysym),
            Some(0x71),
        );
    }
}
