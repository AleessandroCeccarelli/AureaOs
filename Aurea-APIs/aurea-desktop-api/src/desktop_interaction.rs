// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

//! Semantic interactions exchanged between the compositor and desktop shell.

use std::sync::mpsc::{self, Receiver, SendError, Sender, TryRecvError};
use zeroize::Zeroize;

use crate::menus::MenuCommand;
pub use crate::power::{PowerAction, PowerRequestState};

/// Immutable semantic content for the native power-confirmation surface.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PowerConfirmationPresentation {
    pub action: PowerAction,
    pub state: PowerRequestState,
}

/// Shared Shell-to-compositor projection of the current power request.
#[derive(Debug, Clone, Default)]
pub struct PowerConfirmationController {
    request: std::sync::Arc<std::sync::RwLock<Option<PowerConfirmationPresentation>>>,
}

impl PowerConfirmationController {
    /// Publishes the latest request state for immutable render-frame capture.
    pub fn set(&self, request: Option<PowerConfirmationPresentation>) {
        *self
            .request
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = request;
    }

    /// Returns the latest owned presentation snapshot.
    pub fn snapshot(&self) -> Option<PowerConfirmationPresentation> {
        *self
            .request
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

/// Sanitized Bluetooth adapter row for the native Settings render snapshot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BluetoothAdapterPresentation {
    pub id: String,
    pub name: String,
    pub powered: bool,
    /// Whether nearby devices can currently discover this adapter.
    pub discoverable: bool,
    /// Whether this adapter is actively scanning for nearby devices.
    pub discovering: bool,
}

/// Sanitized Bluetooth peer row for the native Settings render snapshot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BluetoothDevicePresentation {
    pub id: String,
    pub name: String,
    pub paired: bool,
    pub connected: bool,
    pub trusted: bool,
    /// Battery percentage reported by the peer, absent when unsupported or unknown.
    pub battery_percentage: Option<u8>,
    pub service_uuids: Vec<String>,
    /// Current session decision for each advertised service profile.
    pub service_access: Vec<(String, BluetoothServiceAccess)>,
}

/// Pairing prompt data safe to render. User-entered secrets are never included.
#[derive(Clone, PartialEq, Eq)]
pub enum BluetoothPairingPresentationKind {
    RequestPinCode,
    RequestPasskey,
    ConfirmPasskey { passkey: u32 },
    AuthorizePairing,
    AuthorizeService { uuid: String },
    DisplayPasskey { passkey: u32, entered: u16 },
    DisplayPinCode { pin_code: String },
}

impl std::fmt::Debug for BluetoothPairingPresentationKind {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::RequestPinCode => formatter.write_str("RequestPinCode"),
            Self::RequestPasskey => formatter.write_str("RequestPasskey"),
            Self::ConfirmPasskey { .. } => formatter.write_str("ConfirmPasskey([REDACTED])"),
            Self::AuthorizePairing => formatter.write_str("AuthorizePairing"),
            Self::AuthorizeService { uuid } => formatter
                .debug_struct("AuthorizeService")
                .field("uuid", uuid)
                .finish(),
            Self::DisplayPasskey { .. } => formatter.write_str("DisplayPasskey([REDACTED])"),
            Self::DisplayPinCode { .. } => formatter.write_str("DisplayPinCode([REDACTED])"),
        }
    }
}

impl Drop for BluetoothPairingPresentationKind {
    fn drop(&mut self) {
        if let Self::DisplayPinCode { pin_code } = self {
            pin_code.zeroize();
        }
    }
}

/// Complete bounded Bluetooth data snapshot consumed by the Settings renderer.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BluetoothSettingsPresentation {
    pub available: bool,
    pub adapters: Vec<BluetoothAdapterPresentation>,
    pub devices: Vec<BluetoothDevicePresentation>,
    pub pending_pairings: Vec<(u64, String, BluetoothPairingPresentationKind)>,
}

/// Shared Shell-to-compositor Bluetooth Settings projection.
#[derive(Debug, Clone, Default)]
pub struct BluetoothSettingsController {
    snapshot: std::sync::Arc<std::sync::RwLock<BluetoothSettingsPresentation>>,
}

impl BluetoothSettingsController {
    /// Publishes an owned, bounded snapshot without exposing user-entered secrets.
    pub fn set(&self, mut snapshot: BluetoothSettingsPresentation) {
        snapshot.adapters.truncate(4);
        snapshot.devices.truncate(12);
        for device in &mut snapshot.devices {
            device.service_uuids.truncate(16);
        }
        snapshot.pending_pairings.truncate(4);
        *self
            .snapshot
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = snapshot;
    }

    /// Returns an owned frame-safe copy.
    pub fn snapshot(&self) -> BluetoothSettingsPresentation {
        self.snapshot
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }
}

/// Identifies the transient desktop panel currently requested for presentation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DesktopPanelKind {
    Overview,
    AppExpose,
    SnapLayouts,
    ContextMenu,
    SystemSettings,
    PowerConfirmation,
    EmojiPicker,
    /// Dock-anchored clipboard history panel.
    ClipboardHistory,
    /// Explicit confirmation before clearing clipboard history.
    ClipboardHistoryClearConfirmation,
}

/// Compatibility name for the shared text-services availability contract.
pub use crate::text_services::TextInputAvailability as InputMethodAvailability;

/// Shared Shell-to-compositor input-method availability projection.
#[derive(Debug, Clone, Default)]
pub struct InputMethodAvailabilityController {
    availability: std::sync::Arc<std::sync::atomic::AtomicU8>,
}

impl InputMethodAvailabilityController {
    pub fn set(&self, availability: InputMethodAvailability) {
        let value = match availability {
            InputMethodAvailability::Unavailable => 0,
            InputMethodAvailability::Inactive => 1,
            InputMethodAvailability::Active => 2,
        };
        self.availability
            .store(value, std::sync::atomic::Ordering::Release);
    }

    pub fn snapshot(&self) -> InputMethodAvailability {
        match self.availability.load(std::sync::atomic::Ordering::Acquire) {
            2 => InputMethodAvailability::Active,
            1 => InputMethodAvailability::Inactive,
            _ => InputMethodAvailability::Unavailable,
        }
    }
}

/// Shared search state for the compositor-owned Emoji Picker.
#[derive(Debug, Clone, Default)]
pub struct EmojiPickerSearchController {
    query: std::sync::Arc<std::sync::RwLock<String>>,
    category_index: std::sync::Arc<std::sync::atomic::AtomicUsize>,
    selected_index: std::sync::Arc<std::sync::atomic::AtomicUsize>,
    selected_variant_index: std::sync::Arc<std::sync::atomic::AtomicUsize>,
}

impl EmojiPickerSearchController {
    /// Replaces the active search query, bounded to avoid untrusted growth.
    pub fn set_query(&self, query: impl AsRef<str>) {
        let query = query.as_ref();
        let bounded: String = unicode_segmentation::UnicodeSegmentation::graphemes(query, true)
            .take(64)
            .collect();
        *self
            .query
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = bounded;
        self.selected_index
            .store(0, std::sync::atomic::Ordering::Release);
        self.selected_variant_index
            .store(0, std::sync::atomic::Ordering::Release);
    }

    /// Returns an owned search query snapshot.
    pub fn query(&self) -> String {
        self.query
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }

    /// Returns the selected category id.
    pub fn category(&self) -> &'static str {
        let index = self
            .category_index
            .load(std::sync::atomic::Ordering::Acquire)
            % crate::emoji::EMOJI_CATEGORIES.len();
        crate::emoji::EMOJI_CATEGORIES[index].id
    }

    /// Returns the selected category label.
    pub fn category_label(&self) -> &'static str {
        let index = self
            .category_index
            .load(std::sync::atomic::Ordering::Acquire)
            % crate::emoji::EMOJI_CATEGORIES.len();
        crate::emoji::EMOJI_CATEGORIES[index].label
    }

    /// Cycles to the next or previous category.
    pub fn cycle_category(&self, backwards: bool) {
        let count = crate::emoji::EMOJI_CATEGORIES.len();
        let mut current = self
            .category_index
            .load(std::sync::atomic::Ordering::Relaxed)
            % count;
        current = if backwards {
            (current + count - 1) % count
        } else {
            (current + 1) % count
        };
        self.category_index
            .store(current, std::sync::atomic::Ordering::Release);
        self.selected_index
            .store(0, std::sync::atomic::Ordering::Release);
        self.selected_variant_index
            .store(0, std::sync::atomic::Ordering::Release);
    }

    /// Returns the currently highlighted result index.
    pub fn selected_index(&self) -> usize {
        self.selected_index
            .load(std::sync::atomic::Ordering::Acquire)
    }

    /// Moves the highlighted result, wrapping within the visible result count.
    pub fn move_selection(&self, delta: isize, result_count: usize) {
        if result_count == 0 {
            self.selected_index
                .store(0, std::sync::atomic::Ordering::Release);
            return;
        }
        let current = self.selected_index() % result_count;
        let next = (current as isize + delta).rem_euclid(result_count as isize) as usize;
        self.selected_index
            .store(next, std::sync::atomic::Ordering::Release);
        self.selected_variant_index
            .store(0, std::sync::atomic::Ordering::Release);
    }

    /// Moves horizontally within the current row without wrapping into
    /// the next row at either edge.
    pub fn move_selection_horizontal(&self, direction: isize, columns: usize, result_count: usize) {
        if columns == 0 || result_count == 0 || direction == 0 {
            if result_count == 0 {
                self.selected_index
                    .store(0, std::sync::atomic::Ordering::Release);
            }
            return;
        }

        let current = self.selected_index().min(result_count - 1);
        let column = current % columns;
        let target_column = column as isize + direction;
        if !(0..columns as isize).contains(&target_column) {
            return;
        }

        let target_index = current / columns * columns + target_column as usize;
        if target_index < result_count {
            self.selected_index
                .store(target_index, std::sync::atomic::Ordering::Release);
            self.selected_variant_index
                .store(0, std::sync::atomic::Ordering::Release);
        }
    }

    /// Moves vertically through a fixed-column result grid without wrapping
    /// into a different row when the user reaches its top or bottom edge.
    pub fn move_selection_vertical(&self, direction: isize, columns: usize, result_count: usize) {
        if columns == 0 || result_count == 0 || direction == 0 {
            if result_count == 0 {
                self.selected_index
                    .store(0, std::sync::atomic::Ordering::Release);
            }
            return;
        }

        let current = self.selected_index().min(result_count - 1);
        let row = current / columns;
        let column = current % columns;
        let target_row = row as isize + direction;
        if target_row < 0 {
            return;
        }

        let target_index = target_row as usize * columns + column;
        if target_index < result_count {
            self.selected_index
                .store(target_index, std::sync::atomic::Ordering::Release);
            self.selected_variant_index
                .store(0, std::sync::atomic::Ordering::Release);
        }
    }

    /// Selects a visible result, clamping stale pointer/keyboard indices.
    pub fn set_selected_index(&self, index: usize, result_count: usize) {
        let selected = if result_count == 0 {
            0
        } else {
            index.min(result_count - 1)
        };
        self.selected_index
            .store(selected, std::sync::atomic::Ordering::Release);
        self.selected_variant_index
            .store(0, std::sync::atomic::Ordering::Release);
    }

    /// Clears both highlighted result and variant after an insertion request.
    ///
    /// The visible result order can change immediately when Shell records a
    /// successful insertion in recents. Resetting at the shared interaction
    /// boundary prevents a pointer-selected index from silently highlighting a
    /// different emoji after that reorder.
    pub fn reset_selection(&self) {
        self.selected_index
            .store(0, std::sync::atomic::Ordering::Release);
        self.selected_variant_index
            .store(0, std::sync::atomic::Ordering::Release);
    }

    /// Returns the active variant index for the highlighted base emoji.
    pub fn selected_variant_index(&self) -> usize {
        self.selected_variant_index
            .load(std::sync::atomic::Ordering::Acquire)
    }

    /// Moves within variants of the highlighted base emoji, wrapping safely.
    pub fn move_variant_selection(&self, delta: isize, variant_count: usize) {
        if variant_count == 0 {
            self.selected_variant_index
                .store(0, std::sync::atomic::Ordering::Release);
            return;
        }
        let current = self.selected_variant_index() % variant_count;
        let next = (current as isize + delta).rem_euclid(variant_count as isize) as usize;
        self.selected_variant_index
            .store(next, std::sync::atomic::Ordering::Release);
    }

    /// Resets variant focus when the highlighted base emoji changes.
    pub fn reset_variant_selection(&self) {
        self.selected_variant_index
            .store(0, std::sync::atomic::Ordering::Release);
    }

    /// Removes the final Unicode grapheme from the active query.
    ///
    /// A grapheme may contain multiple scalar values (for example a letter
    /// followed by a combining accent), so deleting one char is not sufficient.
    pub fn delete_previous_grapheme(&self) {
        use unicode_segmentation::UnicodeSegmentation;

        let mut query = self
            .query
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some((index, _)) = query.grapheme_indices(true).next_back() {
            query.truncate(index);
        }
        self.selected_index
            .store(0, std::sync::atomic::Ordering::Release);
        self.selected_variant_index
            .store(0, std::sync::atomic::Ordering::Release);
    }

    /// Removes the final query word, including preceding whitespace.
    ///
    /// This keeps word-editing behavior inside the shared search controller so
    /// keyboard input methods do not need to mutate query snapshots themselves.
    pub fn delete_previous_word(&self) {
        let mut query = self
            .query
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let trimmed_end = query.trim_end_matches(char::is_whitespace).len();
        let prefix = &query[..trimmed_end];
        let keep_len = prefix
            .rfind(char::is_whitespace)
            .map(|index| prefix[..index].trim_end_matches(char::is_whitespace).len())
            .unwrap_or(0);
        query.truncate(keep_len);
        self.selected_index
            .store(0, std::sync::atomic::Ordering::Release);
        self.selected_variant_index
            .store(0, std::sync::atomic::Ordering::Release);
    }

    /// Clears the active search query.
    pub fn clear(&self) {
        self.set_query("");
        self.category_index
            .store(0, std::sync::atomic::Ordering::Release);
    }
}

/// Shared, bounded recent-emoji projection from Shell to compositor.
#[derive(Debug, Clone, Default)]
pub struct EmojiPickerRecentsController {
    entries: std::sync::Arc<std::sync::RwLock<Vec<String>>>,
}

impl EmojiPickerRecentsController {
    /// Publishes known catalog glyphs, most recent first, without duplicates.
    pub fn set_entries(&self, entries: impl IntoIterator<Item = String>) {
        let mut bounded = Vec::new();
        for glyph in entries {
            if crate::emoji::EMOJI_CATALOG
                .iter()
                .any(|entry| entry.glyph == glyph)
                && !bounded.contains(&glyph)
                && bounded.len() < 12
            {
                bounded.push(glyph);
            }
        }
        *self
            .entries
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = bounded;
    }

    /// Returns an owned, frame-safe snapshot.
    pub fn snapshot(&self) -> Vec<String> {
        self.entries
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }
}

/// A desktop position expressed in logical output coordinates.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct DesktopPosition {
    pub x: i32,
    pub y: i32,
}

/// Stable, technology-independent destinations inside the single System Settings surface.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SettingsSection {
    General,
    Appearance,
    DisplayVideo,
    Network,
    BluetoothDevices,
    Sound,
    Power,
    Keyboard,
    Pointing,
    WindowManagement,
    PrivacySecurity,
    Accessibility,
    About,
}

/// Session decision for one Bluetooth profile exposed by a paired peer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum BluetoothServiceAccess {
    /// Ask whenever BlueZ requests authorization for this profile.
    #[default]
    Ask,
    /// Allow this profile for the current desktop session.
    Allow,
    /// Block this profile for the current desktop session.
    Block,
}

/// User intent emitted by native Bluetooth Settings controls.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum BluetoothSettingsAction {
    SetAdapterPowered {
        adapter_id: String,
        powered: bool,
    },
    SetAdapterDiscoverable {
        adapter_id: String,
        discoverable: bool,
    },
    StartDiscovery {
        adapter_id: String,
    },
    StopDiscovery {
        adapter_id: String,
    },
    PairDevice {
        device_id: String,
    },
    ConnectDevice {
        device_id: String,
    },
    DisconnectDevice {
        device_id: String,
    },
    SetDeviceTrusted {
        device_id: String,
        trusted: bool,
    },
    SetServiceAccess {
        device_id: String,
        service_uuid: String,
        access: BluetoothServiceAccess,
    },
    RemoveDevice {
        adapter_id: String,
        device_id: String,
    },
    AcceptPairing {
        request_id: u64,
    },
    RejectPairing {
        request_id: u64,
    },
}

/// A desktop-level intent resolved from a physical input gesture.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
/// Typed compositor-to-Shell desktop interaction.
pub enum DesktopInteraction {
    WorkspaceChanged {
        index: u8,
    },
    ShowOverview,
    ShowAppExpose,
    ShowSnapLayouts,
    ShowContextMenu {
        position: DesktopPosition,
    },
    /// Opens the native System Settings surface.
    OpenSystemSettings,
    /// Opens the single System Settings surface at one service-owned section.
    OpenSettingsSection {
        section: SettingsSection,
    },
    /// Executes one explicit action from the native Bluetooth Settings page.
    BluetoothSettingsAction(BluetoothSettingsAction),
    /// Applies a user-selected interface locale; keyboard layout is unaffected.
    SetLocale {
        language_tag: String,
    },
    /// Dismisses whichever transient desktop panel is currently active.
    DismissActivePanel,
    /// Toggles the application launcher from the Dock's Aurea mark.
    ToggleLauncher,
    /// Launches the first-party Aurea Terminal application from the Dock.
    LaunchTerminal,
    /// Toggles the shared Shell emoji, GIF and sticker picker.
    ToggleEmojiPicker,
    /// Opens the Dock-anchored clipboard history panel.
    OpenClipboardHistory,
    /// Requests the Shell to clear retained clipboard history after confirmation.
    ClearClipboardHistory,
    /// Inserts text selected from a native Shell input panel into the focused text input.
    CommitInputText {
        selection: crate::emoji::EmojiSelection,
        target: crate::text_services::TextTargetGeneration,
    },
    /// Requests a system power action from a Launcher control.
    PowerActionRequested {
        action: PowerAction,
    },
    /// Confirms the currently displayed Shell power request.
    ConfirmPowerRequest,
    /// Cancels the currently displayed Shell power request.
    CancelPowerRequest,
    /// Dismisses the desktop context menu without affecting other panels.
    DismissContextMenu,
    /// Activates a command selected from the desktop context menu.
    ContextMenuCommandSelected {
        command: MenuCommand,
    },
    DesktopItemSelected {
        id: String,
    },
    DesktopSelectionCleared,
    /// Activates a desktop item after a recognized double-click.
    DesktopItemActivated {
        id: String,
    },
}

/// Shared, thread-safe selection state sampled by compositor render frames.
///
/// The interaction sender publishes selection changes immediately, and the
/// shell mirrors them into its desktop state. The compositor reads an owned
/// snapshot so rendering never holds the lock during GPU preparation.
#[derive(Debug, Clone, Default)]
pub struct DesktopSelectionController {
    selected_item_id: std::sync::Arc<std::sync::RwLock<Option<String>>>,
}

impl DesktopSelectionController {
    /// Publishes the selected desktop item, or clears selection with None.
    pub fn set_selected_item(&self, item_id: Option<String>) {
        *self
            .selected_item_id
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = item_id;
    }

    /// Returns an owned selection snapshot without exposing the lock.
    pub fn selected_item(&self) -> Option<String> {
        self.selected_item_id
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }
}

/// Shared active interface locale sampled by compositor render frames.
#[derive(Debug, Clone)]
pub struct ActiveLocaleController {
    language_tag: std::sync::Arc<std::sync::RwLock<String>>,
}

impl Default for ActiveLocaleController {
    fn default() -> Self {
        Self::new("en-US")
    }
}

impl ActiveLocaleController {
    /// Creates a locale projection with the supplied initial language.
    pub fn new(language_tag: impl Into<String>) -> Self {
        Self {
            language_tag: std::sync::Arc::new(std::sync::RwLock::new(language_tag.into())),
        }
    }

    /// Publishes the active locale after Shell has accepted and persisted it.
    pub fn set(&self, language_tag: impl Into<String>) {
        *self
            .language_tag
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = language_tag.into();
    }

    /// Returns an owned locale snapshot without exposing the lock.
    pub fn snapshot(&self) -> String {
        self.language_tag
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }
}

/// Observable state of the most recent interface-language request.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum LocalePreferenceStatus {
    #[default]
    Idle,
    Pending {
        language_tag: String,
    },
    Saved {
        language_tag: String,
    },
    Failed {
        language_tag: String,
        reason: String,
    },
}

/// Shared status channel for the future Settings language picker.
#[derive(Debug, Clone, Default)]
pub struct LocalePreferenceController {
    status: std::sync::Arc<std::sync::RwLock<LocalePreferenceStatus>>,
}

impl LocalePreferenceController {
    /// Marks a locale request as queued for Shell processing.
    pub fn mark_pending(&self, language_tag: String) {
        *self
            .status
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner) =
            LocalePreferenceStatus::Pending { language_tag };
    }

    /// Publishes the final persistence result for a locale request.
    pub fn complete(&self, language_tag: String, result: Result<(), String>) {
        let status = match result {
            Ok(()) => LocalePreferenceStatus::Saved { language_tag },
            Err(reason) => LocalePreferenceStatus::Failed {
                language_tag,
                reason,
            },
        };
        *self
            .status
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = status;
    }

    /// Returns an owned snapshot of the latest locale request status.
    pub fn snapshot(&self) -> LocalePreferenceStatus {
        self.status
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }
}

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
    locale_preference: LocalePreferenceController,
    active_locale: ActiveLocaleController,
    emoji_picker_search: EmojiPickerSearchController,
    emoji_picker_recents: EmojiPickerRecentsController,
    input_method_availability: InputMethodAvailabilityController,
    bluetooth_settings: BluetoothSettingsController,
    secret_input: crate::credential_interaction::SecretInputController,
}

impl DesktopInteractionSender {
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
    locale_preference: LocalePreferenceController,
    active_locale: ActiveLocaleController,
    settings_section: std::sync::Arc<std::sync::RwLock<SettingsSection>>,
    active_panel: std::sync::Arc<std::sync::RwLock<Option<DesktopPanelKind>>>,
    emoji_picker_recents: EmojiPickerRecentsController,
    input_method_availability: InputMethodAvailabilityController,
    bluetooth_settings: BluetoothSettingsController,
    secret_input: crate::credential_interaction::SecretInputController,
}

impl DesktopInteractionReceiver {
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

    /// Returns the shared Shell-to-compositor power projection.
    pub fn power_confirmation_controller(&self) -> PowerConfirmationController {
        self.power_confirmation.clone()
    }

    /// Returns the shared recent-emoji projection for Shell publication.
    pub fn emoji_picker_recents_controller(&self) -> EmojiPickerRecentsController {
        self.emoji_picker_recents.clone()
    }

    /// Returns the shared input-method availability projection for Shell publication.
    pub fn input_method_availability_controller(&self) -> InputMethodAvailabilityController {
        self.input_method_availability.clone()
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
    let locale_preference = LocalePreferenceController::default();
    let active_locale = ActiveLocaleController::default();
    let emoji_picker_search = EmojiPickerSearchController::default();
    let emoji_picker_recents = EmojiPickerRecentsController::default();
    let input_method_availability = InputMethodAvailabilityController::default();
    let bluetooth_settings = BluetoothSettingsController::default();
    let secret_input = crate::credential_interaction::SecretInputController::default();
    (
        DesktopInteractionSender {
            sender,
            selection: selection.clone(),
            context_menu_open: context_menu_open.clone(),
            context_menu_position: context_menu_position.clone(),
            active_panel: active_panel.clone(),
            settings_section: settings_section.clone(),
            power_confirmation: power_confirmation.clone(),
            locale_preference: locale_preference.clone(),
            active_locale: active_locale.clone(),
            emoji_picker_search,
            emoji_picker_recents: emoji_picker_recents.clone(),
            input_method_availability: input_method_availability.clone(),
            bluetooth_settings: bluetooth_settings.clone(),
            secret_input: secret_input.clone(),
        },
        DesktopInteractionReceiver {
            receiver,
            selection,
            power_confirmation,
            locale_preference,
            active_locale,
            settings_section,
            active_panel: active_panel.clone(),
            emoji_picker_recents,
            input_method_availability,
            bluetooth_settings,
            secret_input,
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bluetooth_settings_controller_publishes_bounded_owned_snapshots() {
        let (sender, receiver) = desktop_interaction_channel();
        let shell = receiver.bluetooth_settings_controller();
        let compositor = sender.bluetooth_settings_controller();

        let snapshot = BluetoothSettingsPresentation {
            available: true,
            adapters: (0..6)
                .map(|index| BluetoothAdapterPresentation {
                    id: format!("adapter-{index}"),
                    name: format!("Adapter {index}"),
                    powered: true,
                    discovering: false,
                })
                .collect(),
            devices: (0..20)
                .map(|index| BluetoothDevicePresentation {
                    id: format!("device-{index}"),
                    name: format!("Device {index}"),
                    paired: false,
                    connected: false,
                    trusted: false,
                })
                .collect(),
            pending_pairings: Vec::new(),
        };

        shell.set(snapshot);
        let rendered = compositor.snapshot();
        assert!(rendered.available);
        assert_eq!(rendered.adapters.len(), 4);
        assert_eq!(rendered.devices.len(), 12);
    }

    #[test]
    fn shell_can_publish_active_panel_state_to_compositor() {
        let (sender, receiver) = desktop_interaction_channel();
        assert_eq!(sender.active_panel(), None);

        receiver.set_active_panel(Some(DesktopPanelKind::SystemSettings));
        assert_eq!(
            sender.active_panel(),
            Some(DesktopPanelKind::SystemSettings)
        );

        receiver.set_active_panel(None);
        assert_eq!(sender.active_panel(), None);
    }

    #[test]
    fn settings_section_navigation_opens_the_single_settings_surface() {
        let (sender, receiver) = desktop_interaction_channel();
        sender
            .open_settings_section(SettingsSection::Network)
            .unwrap();

        assert_eq!(sender.settings_section(), SettingsSection::Network);
        assert_eq!(
            sender.active_panel(),
            Some(DesktopPanelKind::SystemSettings)
        );
        assert!(matches!(
            receiver.try_recv().unwrap(),
            DesktopInteraction::OpenSettingsSection {
                section: SettingsSection::Network
            }
        ));

        receiver.set_settings_section(SettingsSection::Sound);
        assert_eq!(sender.settings_section(), SettingsSection::Sound);
    }

    #[test]
    fn input_method_availability_is_shared_and_defaults_to_unavailable() {
        let (sender, receiver) = desktop_interaction_channel();
        let shell = receiver.input_method_availability_controller();
        let compositor = sender.input_method_availability_controller();

        assert_eq!(compositor.snapshot(), InputMethodAvailability::Unavailable);
        shell.set(InputMethodAvailability::Inactive);
        assert_eq!(compositor.snapshot(), InputMethodAvailability::Inactive);
        shell.set(InputMethodAvailability::Active);
        assert_eq!(compositor.snapshot(), InputMethodAvailability::Active);
        shell.set(InputMethodAvailability::Unavailable);
        assert_eq!(compositor.snapshot(), InputMethodAvailability::Unavailable);
    }

    #[test]
    fn active_locale_projection_is_shared_between_shell_and_compositor() {
        let (sender, receiver) = desktop_interaction_channel();
        let shell_locale = receiver.active_locale_controller();
        let compositor_locale = sender.active_locale_controller();

        shell_locale.set("it-IT");
        assert_eq!(compositor_locale.snapshot(), "it-IT");

        compositor_locale.set("en-GB");
        assert_eq!(shell_locale.snapshot(), "en-GB");
    }

    #[test]
    fn locale_selection_is_delivered_as_a_canonical_tag() {
        let (sender, receiver) = desktop_interaction_channel();
        sender.set_locale("en-GB").unwrap();
        assert_eq!(
            receiver.try_recv(),
            Ok(DesktopInteraction::SetLocale {
                language_tag: "en-GB".to_owned()
            })
        );
        assert_eq!(
            sender.locale_preference_status(),
            LocalePreferenceStatus::Pending {
                language_tag: "en-GB".to_owned()
            }
        );
        receiver
            .locale_preference_controller()
            .complete("en-GB".to_owned(), Ok(()));
        assert_eq!(
            sender.locale_preference_status(),
            LocalePreferenceStatus::Saved {
                language_tag: "en-GB".to_owned()
            }
        );
    }

    #[test]
    fn locale_selection_reports_failure_when_shell_is_unavailable() {
        let (sender, receiver) = desktop_interaction_channel();
        drop(receiver);

        assert!(sender.set_locale("it-IT").is_err());
        assert_eq!(
            sender.locale_preference_status(),
            LocalePreferenceStatus::Failed {
                language_tag: "it-IT".to_owned(),
                reason: "The AureaOS Shell is not available".to_owned(),
            }
        );
    }

    #[test]
    fn channel_delivers_interactions_in_order() {
        let (sender, receiver) = desktop_interaction_channel();
        sender
            .send(DesktopInteraction::WorkspaceChanged { index: 1 })
            .unwrap();
        sender.send(DesktopInteraction::ShowOverview).unwrap();

        assert_eq!(
            receiver.try_recv(),
            Ok(DesktopInteraction::WorkspaceChanged { index: 1 })
        );
        assert_eq!(receiver.try_recv(), Ok(DesktopInteraction::ShowOverview));
        assert_eq!(receiver.try_recv(), Err(TryRecvError::Empty));
    }

    #[test]
    fn shell_and_compositor_share_selection_without_sharing_mutable_guards() {
        let (sender, receiver) = desktop_interaction_channel();
        let shell_selection = receiver.selection_controller();
        let compositor_selection = sender.selection_controller();

        shell_selection.set_selected_item(Some("system:trash".to_owned()));
        assert_eq!(
            compositor_selection.selected_item().as_deref(),
            Some("system:trash")
        );

        compositor_selection.set_selected_item(None);
        assert_eq!(shell_selection.selected_item(), None);
    }

    #[test]
    fn sending_selection_publishes_frame_state_without_waiting_for_shell_poll() {
        let (sender, receiver) = desktop_interaction_channel();

        sender
            .send(DesktopInteraction::DesktopItemSelected {
                id: "system:trash".to_owned(),
            })
            .unwrap();

        assert_eq!(
            sender.selection_controller().selected_item().as_deref(),
            Some("system:trash")
        );
        assert_eq!(
            receiver.try_recv(),
            Ok(DesktopInteraction::DesktopItemSelected {
                id: "system:trash".to_owned(),
            })
        );

        sender
            .send(DesktopInteraction::DesktopSelectionCleared)
            .unwrap();
        assert_eq!(sender.selection_controller().selected_item(), None);
    }

    #[test]
    fn context_menu_open_state_tracks_show_and_dismiss_interactions() {
        let (sender, receiver) = desktop_interaction_channel();
        let position = DesktopPosition { x: 40, y: 80 };

        assert!(!sender.context_menu_is_open());
        sender
            .send(DesktopInteraction::ShowContextMenu { position })
            .unwrap();
        assert!(sender.context_menu_is_open());
        assert_eq!(sender.context_menu_position(), Some(position));
        assert_eq!(
            receiver.try_recv(),
            Ok(DesktopInteraction::ShowContextMenu { position })
        );

        sender
            .send(DesktopInteraction::ContextMenuCommandSelected {
                command: MenuCommand::SetAsWallpaper,
            })
            .unwrap();
        assert!(!sender.context_menu_is_open());
        assert_eq!(
            receiver.try_recv(),
            Ok(DesktopInteraction::ContextMenuCommandSelected {
                command: MenuCommand::SetAsWallpaper,
            })
        );

        sender.send(DesktopInteraction::DismissContextMenu).unwrap();
        assert!(!sender.context_menu_is_open());
        assert_eq!(sender.context_menu_position(), None);
        assert_eq!(
            receiver.try_recv(),
            Ok(DesktopInteraction::DismissContextMenu)
        );
    }

    #[test]
    fn panel_snapshot_tracks_overview_expose_and_dismissal() {
        let (sender, receiver) = desktop_interaction_channel();

        sender.send(DesktopInteraction::ShowOverview).unwrap();
        assert_eq!(sender.active_panel(), Some(DesktopPanelKind::Overview));
        assert_eq!(receiver.try_recv(), Ok(DesktopInteraction::ShowOverview));

        sender.send(DesktopInteraction::ShowAppExpose).unwrap();
        assert_eq!(sender.active_panel(), Some(DesktopPanelKind::AppExpose));
        assert_eq!(receiver.try_recv(), Ok(DesktopInteraction::ShowAppExpose));

        sender.send(DesktopInteraction::ShowSnapLayouts).unwrap();
        assert_eq!(sender.active_panel(), Some(DesktopPanelKind::SnapLayouts));
        assert_eq!(receiver.try_recv(), Ok(DesktopInteraction::ShowSnapLayouts));

        let position = DesktopPosition { x: 80, y: 120 };
        sender
            .send(DesktopInteraction::ShowContextMenu { position })
            .unwrap();
        assert_eq!(sender.active_panel(), Some(DesktopPanelKind::ContextMenu));
        assert_eq!(sender.context_menu_position(), Some(position));
        assert_eq!(
            receiver.try_recv(),
            Ok(DesktopInteraction::ShowContextMenu { position })
        );

        sender.send(DesktopInteraction::DismissActivePanel).unwrap();
        assert_eq!(sender.active_panel(), None);
        assert_eq!(sender.context_menu_position(), None);
        assert_eq!(
            receiver.try_recv(),
            Ok(DesktopInteraction::DismissActivePanel)
        );
    }

    #[test]
    fn emoji_variant_selection_wraps_and_resets_with_result_changes() {
        let controller = EmojiPickerSearchController::default();

        controller.move_variant_selection(-1, 3);
        assert_eq!(controller.selected_variant_index(), 2);

        controller.move_variant_selection(1, 3);
        assert_eq!(controller.selected_variant_index(), 0);

        controller.move_variant_selection(1, 0);
        assert_eq!(controller.selected_variant_index(), 0);

        controller.move_variant_selection(1, 3);
        controller.set_selected_index(1, 4);
        assert_eq!(controller.selected_variant_index(), 0);

        controller.move_variant_selection(2, 3);
        controller.set_query("smile");
        assert_eq!(controller.selected_variant_index(), 0);
    }

    #[test]
    fn emoji_insertion_request_resets_pointer_and_keyboard_selection() {
        let (sender, receiver) = desktop_interaction_channel();
        let search = sender.emoji_picker_search_controller();

        search.set_selected_index(7, 12);
        search.move_variant_selection(2, 4);
        sender
            .send(DesktopInteraction::CommitInputText {
                selection: crate::emoji::EmojiSelection::from_glyph("😀").expect("catalog emoji"),
                target: crate::text_services::TextTargetGeneration::from_compositor(0, 0),
            })
            .unwrap();

        assert_eq!(search.selected_index(), 0);
        assert_eq!(search.selected_variant_index(), 0);
        assert_eq!(
            receiver.try_recv(),
            Ok(DesktopInteraction::CommitInputText {
                selection: crate::emoji::EmojiSelection::from_glyph("😀").expect("catalog emoji"),
                target: crate::text_services::TextTargetGeneration::from_compositor(0, 0),
            })
        );
    }

    #[test]
    fn receiver_reports_disconnected_sender() {
        let (sender, receiver) = desktop_interaction_channel();
        drop(sender);

        assert_eq!(receiver.try_recv(), Err(TryRecvError::Disconnected));
    }
}
