// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2026 Alessandro Ceccarelli
//
// Shell runtime composition root. Domain behavior lives in focused submodules.

mod appearance;
mod bluetooth;
mod clipboard;
mod dock;
mod dock_presentation;
mod clipboard_panel;
mod consent;
mod hardware_keys;
pub(crate) mod font_catalog;
mod font_catalog_bus;
mod interaction;
mod lifecycle;
mod network;
mod notifications;
mod power;
mod permission_bus;
mod preferences;
mod presentation;
mod shield_settings;
mod push;
mod text;

use std::{
    collections::VecDeque,
    sync::mpsc::{self, Receiver, RecvTimeoutError},
    time::{Duration, Instant},
};

use crate::keyboard_layout_store::KeyboardLayoutStore;
use crate::locale_preferences_store::LocalePreferencesStore;
use aurea_clipboard::ClipboardService;
use aurea_desktop_api::input::keyboard::KeyboardLayoutManager;
use aurea_desktop_api::text_services::{
    MAX_PENDING_TEXT_INSERTIONS, TextInsertionController, TextInsertionOutcome,
    TextInsertionRequest, TextInsertionResponse,
};
use aurea_human_interfaces::{localization::Locale, resolve_motion};
use aurea_text_services::TextServices;
use std::sync::Arc;

use aurea_power_manager::{
    LogindBackend, PowerManagerError, PowerRequestSnapshot, ShellConfirmationHandle,
};

use aurea_desktop_api::desktop::{
    DockPresentationController, DockPresentationMode, DockPresentationStyle,
};
use aurea_desktop_api::desktop_interaction::{
    ActiveLocaleController, DesktopInteraction, DesktopInteractionReceiver,
    DesktopSelectionController, LocalePreferenceController, PowerConfirmationController,
    PowerConfirmationPresentation,
};
use aurea_desktop_api::input::{
    DesktopPointerBehaviorController, DesktopPointerBehaviorSettings, InputDeviceId,
    PenSettingsController, PointerSettings, PointerSettingsController,
    TouchpadGestureProfileController, TouchpadSettings, TouchpadSettingsController,
    TouchscreenController, desktop_pointer_behavior_channel, pointer_settings_channel,
    touchpad_settings_channel,
};

use aurea_desktop_api::appearance::{ColorScheme, MotionRole};
use aurea_desktop_api::display::{DisplayColorAdjustment, DisplayColorController};
use aurea_desktop_api::tiling::{TilingSettingsController, WorkspaceTilingSettings};

use crate::desktop::{DesktopPanel, DesktopState, DesktopTheme, DockMode, NightLightState};
use crate::dispatcher::{self, RuntimeCommand};
use crate::error::ShellError;
use crate::event::ShellEvent;
use crate::session::{DesktopSession, SessionState};
use crate::state::{ShellLifecycle, ShellState};

/// Maximum number of semantic interactions retained for the shell consumer.
const MAX_PENDING_DESKTOP_INTERACTIONS: usize = 32;

/// Backends and controllers used to translate physical hardware keys into OSD
/// updates. Kept together because they share one runtime attachment lifecycle.
type HardwareKeys = (
    aurea_desktop_api::desktop_interaction::HardwareKeyController,
    Arc<dyn aurea_system_status::VolumeBackend>,
    Arc<dyn aurea_system_status::BrightnessBackend>,
    aurea_desktop_api::desktop_interaction::OsdController,
);

/// Owns the runtime and desktop session lifecycles.
pub struct ShellRuntime {
    lifecycle: ShellLifecycle,
    session: DesktopSession,
    desktop: DesktopState,
    display_color: DisplayColorController,
    touchpad_settings: TouchpadSettingsController,
    pointer_settings: PointerSettingsController,
    pen_settings: Option<PenSettingsController>,
    touchscreen: Option<TouchscreenController>,
    touchpad_gesture_profiles: Option<TouchpadGestureProfileController>,
    desktop_pointer_behavior: DesktopPointerBehaviorController,
    dock_presentation: dock_presentation::DockPresentationManager,
    dock_preferences: Option<dock::DockPreferencesManager>,
    application_menus: Option<aurea_desktop_api::desktop::ApplicationMenuBarController>,
    dock_system_status: Option<aurea_desktop_api::desktop::DockSystemStatusController>,
    shield_status: Option<aurea_desktop_api::security::ShieldProtectionStatusController>,
    shield_settings_receiver: Option<aurea_desktop_api::security::ShieldSettingsReceiver>,
    shield_settings_controller: Option<aurea_desktop_api::security::ShieldSettingsController>,
    shield_preferences: Option<aurea_desktop_api::security::ShieldProtectionPreferencesController>,
    shield_page_session: Option<crate::desktop::settings::shield_protection::ShieldProtectionPageSession>,
    shield_settings_page: Option<aurea_desktop_api::desktop_interaction::ShieldSettingsPageController>,
    shield_services: Option<Arc<std::sync::Mutex<crate::shield_services::ShieldServicesManager>>>,
    last_shield_status: Option<aurea_desktop_api::security::ShieldProtectionSnapshot>,
    dock_favorites: Option<aurea_desktop_api::desktop::DockFavoritesController>,
    applications: Option<aurea_desktop_api::desktop::DesktopApplicationsController>,
    network_monitor: Option<aurea_system_status::NetworkManagerMonitor>,
    bluetooth_monitor: Option<aurea_system_status::BluetoothServiceMonitor>,
    bluetooth_inventory_monitor: Option<aurea_system_status::BluetoothInventoryMonitor>,
    bluetooth_commands: Option<aurea_system_status::BluetoothCommandService>,
    completed_bluetooth_commands: VecDeque<aurea_system_status::BluetoothCommandResult>,
    bluetooth_pairing_broker: Option<aurea_system_status::PairingRequestBroker>,
    bluetooth_service_permissions:
        Option<aurea_system_status::BluetoothServicePermissionController>,
    bluetooth_pairing_agent: Option<aurea_system_status::BluetoothPairingAgentService>,
    dock_windows: Option<aurea_desktop_api::desktop::DockWindowsController>,
    tiling_settings: TilingSettingsController,
    reduced_motion: bool,
    reduced_transparency: bool,
    accessibility_updates:
        Option<std::sync::mpsc::Receiver<aurea_desktop_api::accessibility::AccessibilitySnapshot>>,
    appearance_controller: Option<aurea_desktop_api::appearance::AppearanceController>,
    pending_desktop_interactions: VecDeque<DesktopInteraction>,
    desktop_selection: DesktopSelectionController,
    power_confirmation: PowerConfirmationController,
    locale_preference: LocalePreferenceController,
    active_locale: ActiveLocaleController,
    power_request_receiver: Option<Receiver<PowerRequestSnapshot>>,
    pending_power_request: Option<PowerRequestSnapshot>,
    power_confirmation_handle: Option<ShellConfirmationHandle<LogindBackend>>,
    power_result_receiver: Option<Receiver<Result<PowerRequestSnapshot, PowerManagerError>>>,
    last_power_result: Option<Result<PowerRequestSnapshot, PowerManagerError>>,
    power_confirmation_in_progress: bool,
    text_insertion_controller: Option<TextInsertionController>,
    pending_text_insertions: VecDeque<(String, Instant, TextInsertionResponse)>,
    text_services: TextServices,
    font_catalog_monitor: Option<font_catalog::FontCatalogMonitor>,
    font_descriptor_preparer: Option<Arc<font_catalog::FontDescriptorPreparer>>,
    desktop_bus: Option<font_catalog_bus::DesktopBusSession>,
    appearance_manager: Option<Arc<crate::appearance::AppearanceManager>>,
    clipboard_service: Option<Arc<ClipboardService>>,
    clipboard_ipc: Option<crate::clipboard_ipc::ClipboardIpcSession>,
    notifications: Option<Arc<aurea_notifications::NotificationManager>>,
    notification_toasts:
        Option<aurea_desktop_api::desktop_interaction::NotificationToastController>,
    notification_bus: Option<crate::notification_bus::NotificationBusSession>,
    push_bus: Option<crate::push_bus::PushBusSession>,
    notification_center: Option<(
        aurea_desktop_api::desktop_interaction::NotificationCenterController,
        std::sync::Arc<dyn crate::notification_toasts::ApplicationNames>,
    )>,
    quick_tiles: Option<std::sync::Mutex<crate::quick_tiles::QuickTilesService>>,
    quick_sliders: Option<crate::quick_sliders::QuickSlidersService>,
    hardware_keys: Option<HardwareKeys>,
    notification_settings:
        Option<aurea_desktop_api::desktop_interaction::NotificationSettingsController>,
    clipboard_history: Option<std::sync::Arc<crate::clipboard_history::ClipboardHistorySession>>,
    clipboard_panel:
        Option<aurea_desktop_api::desktop_interaction::ClipboardHistoryPanelController>,
    pending_history_pastes: VecDeque<(Instant, TextInsertionResponse)>,
    permission_broker: Option<Arc<dyn aurea_desktop_api::application::PermissionBroker>>,
    permission_administration:
        Option<Arc<dyn aurea_desktop_api::application::PermissionBrokerAdministration>>,
    permission_session_id: Option<String>,
    permission_session_removed_events: Option<Receiver<String>>,
    permission_session_removed: bool,
    permission_session_ended: bool,
    permission_cleanup_retry_at: Option<Instant>,
    permission_consent: Option<crate::permission_consent::PermissionConsentController>,
    permission_consent_adapter: Option<crate::permission_consent::ShellPermissionConsent>,
    permission_consent_presentation:
        Option<aurea_desktop_api::desktop_interaction::PermissionConsentController>,
    pending_permission_consents: VecDeque<crate::permission_consent::PendingPermissionConsent>,
    emoji_recents_controller:
        Option<aurea_desktop_api::desktop_interaction::EmojiPickerRecentsController>,
    keyboard_layout_manager: Option<Arc<dyn KeyboardLayoutManager>>,
    display_name: Option<String>,
    keyboard_shortcuts:
        Option<aurea_desktop_api::input::keyboard::KeyboardShortcutSettingsController>,
    keyboard_layout_results:
        Option<Receiver<aurea_desktop_api::input::keyboard::KeyboardLayoutApplyResult>>,
}

impl ShellRuntime {
    /// Stores the compositor display identity for child application launches.
    pub fn set_display_name(&mut self, display_name: String) {
        self.display_name = Some(display_name);
    }

    /// Starts a catalog-validated desktop entry with this session's display.
    pub(crate) fn launch_desktop_entry(
        &self,
        desktop_entry_id: &str,
    ) -> std::io::Result<std::process::Child> {
        let mut command = std::process::Command::new("gtk-launch");
        command.arg(desktop_entry_id);
        if let Some(display_name) = self.display_name.as_deref() {
            command.env("WAYLAND_DISPLAY", display_name);
        }
        command.spawn()
    }

    /// Connects trusted Settings commands to the Shell-owned Shield supervisor.
    pub(crate) fn attach_shield_settings(
        &mut self,
        controller: aurea_desktop_api::security::ShieldSettingsController,
        receiver: aurea_desktop_api::security::ShieldSettingsReceiver,
        preferences: aurea_desktop_api::security::ShieldProtectionPreferencesController,
        services: Arc<std::sync::Mutex<crate::shield_services::ShieldServicesManager>>,
    ) {
        self.shield_settings_controller = Some(controller);
        self.shield_settings_receiver = Some(receiver);
        self.shield_preferences = Some(preferences.clone());
        self.shield_services = Some(services);
        self.initialize_shield_page_session(preferences);
    }

    fn initialize_shield_page_session(
        &mut self,
        preferences: aurea_desktop_api::security::ShieldProtectionPreferencesController,
    ) {
        let (Some(settings), Some(status)) = (
            self.shield_settings_controller.clone(),
            self.shield_status.clone(),
        ) else {
            return;
        };
        self.shield_page_session = Some(
            crate::desktop::settings::shield_protection::ShieldProtectionPageSession::new(
                settings,
                preferences,
                status,
            ),
        );
    }

    /// Returns the live Shield page coordinator to the Settings presentation layer.
    pub(crate) fn shield_page_session(
        &mut self,
    ) -> Option<&mut crate::desktop::settings::shield_protection::ShieldProtectionPageSession> {
        self.shield_page_session.as_mut()
    }

    /// Returns the revisioned persisted Shield preference source for Settings.
    pub(crate) fn shield_preferences_controller(
        &self,
    ) -> Option<aurea_desktop_api::security::ShieldProtectionPreferencesController> {
        self.shield_preferences.clone()
    }

    /// Returns the trusted in-process Settings capability for Shield preferences.
    pub(crate) fn shield_settings_controller(
        &self,
    ) -> Option<aurea_desktop_api::security::ShieldSettingsController> {
        self.shield_settings_controller.clone()
    }

    /// Attaches the live Shell-to-compositor touchpad gesture profile channel.
    pub fn attach_touchpad_gesture_profile_controller(
        &mut self,
        controller: TouchpadGestureProfileController,
    ) {
        self.touchpad_gesture_profiles = Some(controller);
    }

    /// Submits a validated per-device touchpad gesture profile.
    pub fn set_touchpad_gesture_profile(
        &self,
        device: InputDeviceId,
        profile: aurea_desktop_api::input::GestureProfile,
    ) -> bool {
        self.touchpad_gesture_profiles
            .as_ref()
            .is_some_and(|controller| controller.set(device, profile).is_ok())
    }

    /// Attaches the live Shell-to-compositor touchscreen management channel.
    pub fn attach_touchscreen_controller(&mut self, controller: TouchscreenController) {
        self.touchscreen = Some(controller);
    }

    /// Submits an affine calibration update for one connected touchscreen.
    pub fn set_touchscreen_calibration(
        &self,
        device: InputDeviceId,
        coefficients: [f64; 6],
    ) -> bool {
        self.touchscreen
            .as_ref()
            .is_some_and(|controller| controller.set_calibration(device, coefficients).is_ok())
    }

    /// Starts guided five-point calibration for one connected touchscreen.
    pub fn begin_touchscreen_guided_calibration(&self, device: InputDeviceId) -> bool {
        self.touchscreen
            .as_ref()
            .is_some_and(|controller| controller.begin_guided_calibration(device).is_ok())
    }

    /// Confirms and persists the candidate from a completed guided calibration.
    pub fn confirm_touchscreen_guided_calibration(&self, device: InputDeviceId) -> bool {
        self.touchscreen
            .as_ref()
            .is_some_and(|controller| controller.confirm_guided_calibration(device).is_ok())
    }

    /// Cancels guided calibration while retaining the active profile.
    pub fn cancel_touchscreen_guided_calibration(&self, device: InputDeviceId) -> bool {
        self.touchscreen
            .as_ref()
            .is_some_and(|controller| controller.cancel_guided_calibration(device).is_ok())
    }

    /// Resets one connected touchscreen to identity calibration.
    pub fn reset_touchscreen_calibration(&self, device: InputDeviceId) -> bool {
        self.touchscreen
            .as_ref()
            .is_some_and(|controller| controller.reset_calibration(device).is_ok())
    }

    /// Assigns one connected touchscreen to a live compositor output.
    pub fn assign_touchscreen_output(
        &self,
        device: InputDeviceId,
        output: aurea_desktop_api::display::DisplayId,
    ) -> bool {
        self.touchscreen
            .as_ref()
            .is_some_and(|controller| controller.assign_output(device, output).is_ok())
    }

    /// Removes the explicit output assignment for one connected touchscreen.
    pub fn unassign_touchscreen_output(&self, device: InputDeviceId) -> bool {
        self.touchscreen
            .as_ref()
            .is_some_and(|controller| controller.unassign_output(device).is_ok())
    }

    /// Attaches the live Shell-to-compositor pen preference channel.
    pub fn attach_pen_settings_controller(&mut self, controller: PenSettingsController) {
        self.pen_settings = Some(controller);
    }

    /// Publishes the discovered Freedesktop applications into Launcher state.
    pub fn set_application_catalog(&mut self, catalog: crate::desktop::ApplicationCatalog) {
        let entries = catalog
            .applications()
            .iter()
            .map(
                |application| aurea_desktop_api::desktop::DesktopApplication {
                    desktop_entry_id: application.desktop_entry_id().to_owned(),
                    name: application.name().to_owned(),
                    icon: application.icon().map(str::to_owned),
                    comment: application.comment().map(str::to_owned),
                    categories: application.categories().to_vec(),
                    keywords: application.keywords().to_vec(),
                },
            )
            .collect::<Vec<_>>();
        if let Some(controller) = &self.applications {
            controller.publish(entries);
        }
        self.desktop
            .launcher
            .set_applications(catalog.applications().to_vec());
    }

    pub fn attach_application_catalog_controller(
        &mut self,
        controller: aurea_desktop_api::desktop::DesktopApplicationsController,
    ) {
        self.applications = Some(controller);
    }

    /// Attaches the Shell-to-compositor application menu snapshot channel.
    pub fn attach_application_menu_controller(
        &mut self,
        controller: aurea_desktop_api::desktop::ApplicationMenuBarController,
    ) {
        self.application_menus = Some(controller);
    }

    /// Publishes the focused application's validated menu bar to the compositor.
    ///
    /// Pass None when focus leaves an application surface or the focused app
    /// does not expose a menu bar. Command execution remains app-owned.
    pub fn publish_application_menu(
        &self,
        request: Option<aurea_desktop_api::application_menu_requests::ApplicationMenuBarRequest>,
    ) -> bool {
        self.application_menus
            .as_ref()
            .is_some_and(|controller| controller.publish(request))
    }

    /// Attaches the shared Shell-to-compositor Dock favorites channel.
    pub fn attach_dock_favorites_controller(
        &mut self,
        controller: aurea_desktop_api::desktop::DockFavoritesController,
    ) {
        self.dock_favorites = Some(controller);
        self.publish_dock_favorites();
    }

    /// Publishes stable favorite identities in their current five-slot order.
    pub fn publish_dock_favorites(&self) -> bool {
        dock::DockFavoritesManager.publish(&self.desktop.dock, self.dock_favorites.as_ref())
    }

    /// Attaches the shared effective Shield status source.
    ///
    /// The Shield worker owns publication; Shell and Settings consume the
    /// immutable revisioned snapshot without inferring health from preferences.
    pub fn attach_shield_status_controller(
        &mut self,
        controller: aurea_desktop_api::security::ShieldProtectionStatusController,
    ) {
        self.last_shield_status = Some(controller.snapshot());
        self.shield_status = Some(controller.clone());
        if let Some(preferences) = self.shield_preferences.clone() {
            self.initialize_shield_page_session(preferences);
        }
    }

    /// Returns the latest confirmed effective Shield state, when Shield is available.
    pub fn shield_protection_snapshot(
        &self,
    ) -> Option<aurea_desktop_api::security::ShieldProtectionSnapshot> {
        self.shield_status.as_ref().map(|controller| controller.snapshot())
    }

    /// Attaches the shared Shell-to-compositor System Area status channel.
    pub fn attach_dock_system_status_controller(
        &mut self,
        controller: aurea_desktop_api::desktop::DockSystemStatusController,
    ) {
        self.dock_system_status = Some(controller);
        self.publish_dock_system_status();
    }

    /// Publishes the current Shell status as a technology-independent API snapshot.
    ///
    /// Hardware state remains owned by system services; this method only maps
    /// the already-received Shell model into the compositor presentation contract.
    pub fn publish_dock_system_status(&self) -> bool {
        use aurea_desktop_api::desktop::{
            DockAudioSnapshot, DockBluetoothActivity, DockBluetoothSnapshot, DockEthernetSpeed,
            DockNetworkState, DockServiceKind, DockServiceSnapshot, DockSystemStatusSnapshot,
        };

        let Some(controller) = self.dock_system_status.as_ref() else {
            return false;
        };
        let status = &self.desktop.system_status;
        let network = match status.network() {
            crate::desktop::NetworkStatus::Unavailable => DockNetworkState::Unavailable,
            crate::desktop::NetworkStatus::Disconnected => DockNetworkState::Disconnected,
            crate::desktop::NetworkStatus::WirelessDisabled => DockNetworkState::WirelessDisabled,
            crate::desktop::NetworkStatus::WirelessDisconnected => {
                DockNetworkState::WirelessDisconnected
            }
            crate::desktop::NetworkStatus::EthernetDisconnected => {
                DockNetworkState::EthernetDisconnected
            }
            crate::desktop::NetworkStatus::Wireless { signal_percent } => {
                DockNetworkState::Wireless { signal_percent }
            }
            crate::desktop::NetworkStatus::Ethernet { speed } => DockNetworkState::Ethernet {
                speed: speed.map(|speed| match speed {
                    crate::desktop::EthernetLinkSpeed::Mbps10 => DockEthernetSpeed::Mbps10,
                    crate::desktop::EthernetLinkSpeed::Mbps100 => DockEthernetSpeed::Mbps100,
                    crate::desktop::EthernetLinkSpeed::Mbps1000 => DockEthernetSpeed::Mbps1000,
                    crate::desktop::EthernetLinkSpeed::Gbps2_5 => DockEthernetSpeed::Gbps2_5,
                    crate::desktop::EthernetLinkSpeed::Gbps10 => DockEthernetSpeed::Gbps10,
                }),
            },
            crate::desktop::NetworkStatus::Wired => DockNetworkState::Ethernet { speed: None },
        };
        let bluetooth = status.bluetooth();
        let activity = match status.bluetooth_activity() {
            crate::desktop::BluetoothActivity::Idle => DockBluetoothActivity::Idle,
            crate::desktop::BluetoothActivity::Discovering => DockBluetoothActivity::Discovering,
            crate::desktop::BluetoothActivity::Pairing => DockBluetoothActivity::Pairing,
        };
        let audio = status.audio();
        let additional_services = status
            .additional_services()
            .iter()
            .map(|service| DockServiceSnapshot {
                id: service.id.clone(),
                name: service.name.clone(),
                kind: match service.kind {
                    crate::desktop::SystemServiceKind::Usb => DockServiceKind::Usb,
                    crate::desktop::SystemServiceKind::Printer => DockServiceKind::Printer,
                    crate::desktop::SystemServiceKind::RemovableStorage => {
                        DockServiceKind::RemovableStorage
                    }
                    crate::desktop::SystemServiceKind::Other => DockServiceKind::Other,
                },
            })
            .collect();
        controller.publish(DockSystemStatusSnapshot {
            clock_text: status.clock_text().map(str::to_owned),
            audio: DockAudioSnapshot {
                muted: audio.muted,
                volume_percent: audio.volume_percent,
                output_name: audio.output_name.clone(),
            },
            network,
            bluetooth: DockBluetoothSnapshot {
                available: bluetooth.available,
                enabled: bluetooth.enabled,
                connected_devices: bluetooth.connected_devices,
                activity,
            },
            additional_services,
        })
    }

    /// Attaches the compositor-owned running-window snapshot shared with the Dock.
    pub fn attach_dock_windows_controller(
        &mut self,
        controller: aurea_desktop_api::desktop::DockWindowsController,
    ) {
        self.dock_windows = Some(controller);
    }

    /// Attaches the shared Shell-to-compositor Dock preview channel.
    pub fn attach_dock_preview_controller(
        &mut self,
        controller: aurea_desktop_api::desktop::DockPreviewController,
    ) {
        self.dock_presentation.attach_previews(controller);
        self.publish_motion_policy();
    }

    /// Publishes the currently hovered application preview to the compositor.
    pub fn set_dock_preview_hover(&mut self, app_id: Option<&str>) -> bool {
        let app_id = if self.desktop.dock.window_previews_enabled() {
            app_id
        } else {
            None
        };
        let request = self.desktop.dock.hover_running_application(app_id);
        let snapshot = request.map(|request| aurea_desktop_api::desktop::DockPreviewSnapshot {
            app_id: request.app_id,
            windows: request
                .windows
                .into_iter()
                .map(|window| aurea_desktop_api::desktop::DockPreviewWindow {
                    window_id: window.window_id,
                    title: window.title,
                    workspace_id: window.workspace_id,
                    workspace: window.workspace,
                    focused: window.focused,
                    minimized: window.minimized,
                })
                .collect(),
        });
        self.dock_presentation.publish_preview(snapshot)
    }

    /// Refreshes Dock running-window records from the latest compositor snapshot.
    pub fn sync_dock_windows(&mut self) -> bool {
        let Some(controller) = self.dock_windows.as_ref() else {
            return false;
        };
        let active_app = self
            .desktop
            .dock
            .window_previews()
            .active_group()
            .map(|group| group.app_id.clone());
        let windows = controller
            .snapshot()
            .into_iter()
            .map(|window| crate::desktop::RunningApp {
                window_id: window.window_id,
                app_id: window.app_id,
                title: window.title,
                workspace_id: window.workspace_id,
                workspace: window.workspace,
                focused: window.focused,
                minimized: window.minimized,
            });
        let changed = self.desktop.dock.sync_running_apps(windows);
        if changed && active_app.is_some() {
            self.set_dock_preview_hover(active_app.as_deref());
        }
        changed
    }

    /// Creates a runtime that has not been started yet.
    pub fn new() -> Self {
        Self::with_display_color(DisplayColorController::new())
    }

    /// Creates a runtime connected to the compositor's shared display policy.
    pub fn with_display_color(display_color: DisplayColorController) -> Self {
        let (touchpad_settings, _touchpad_receiver) = touchpad_settings_channel();
        let (pointer_settings, _pointer_receiver) = pointer_settings_channel();
        let (desktop_pointer_behavior, _desktop_pointer_behavior_receiver) =
            desktop_pointer_behavior_channel();
        Self::with_controllers(
            display_color,
            touchpad_settings,
            pointer_settings,
            desktop_pointer_behavior,
        )
    }

    /// Creates a runtime with shared display, touchpad and pointer policy channels.
    pub fn with_controllers(
        display_color: DisplayColorController,
        touchpad_settings: TouchpadSettingsController,
        pointer_settings: PointerSettingsController,
        desktop_pointer_behavior: DesktopPointerBehaviorController,
    ) -> Self {
        Self::with_controllers_and_dock(
            display_color,
            touchpad_settings,
            pointer_settings,
            desktop_pointer_behavior,
            DockPresentationController::new(),
        )
    }

    /// Creates a runtime sharing the Dock presentation policy with the compositor.
    pub fn with_controllers_and_dock(
        display_color: DisplayColorController,
        touchpad_settings: TouchpadSettingsController,
        pointer_settings: PointerSettingsController,
        desktop_pointer_behavior: DesktopPointerBehaviorController,
        dock_presentation: DockPresentationController,
    ) -> Self {
        Self::with_controllers_and_dock_and_tiling(
            display_color,
            touchpad_settings,
            pointer_settings,
            desktop_pointer_behavior,
            dock_presentation,
            TilingSettingsController::default(),
        )
    }

    /// Creates a runtime sharing workspace tiling preferences with the compositor.
    pub fn with_controllers_and_dock_and_tiling(
        display_color: DisplayColorController,
        touchpad_settings: TouchpadSettingsController,
        pointer_settings: PointerSettingsController,
        desktop_pointer_behavior: DesktopPointerBehaviorController,
        dock_presentation: DockPresentationController,
        tiling_settings: TilingSettingsController,
    ) -> Self {
        let mut desktop = DesktopState::default();
        let dock_preferences = dock::DockPreferencesManager::new().ok();
        if let Some(preferences) = dock_preferences.as_ref().and_then(|manager| manager.load().ok()) {
            desktop.dock.set_mode(preferences.mode);
            desktop.dock.set_display_scope(preferences.display_scope);
            desktop
                .dock
                .set_window_previews_enabled(preferences.window_previews_enabled);
            desktop
                .dock
                .quick_launch_mut()
                .replace_from_desktop_entry_ids(preferences.favorite_desktop_entry_ids);
        }
        let dock_presentation = dock_presentation::DockPresentationManager::new(dock_presentation);
        let _ = dock_presentation.set_style(DockPresentationStyle {
            quick_launch_count: desktop.dock.quick_launch().entries().len(),
            ..DockPresentationStyle::default()
        });
        let entrance = resolve_motion(MotionRole::Entrance, ColorScheme::Light, false)
            .expect("canonical AureaOS entrance motion must resolve");
        let exit = resolve_motion(MotionRole::Exit, ColorScheme::Light, false)
            .expect("canonical AureaOS exit motion must resolve");
        let _ = dock_presentation.set_motion_policy(entrance, exit);
        let runtime = Self {
            lifecycle: ShellLifecycle::new(),
            session: DesktopSession::new(),
            desktop,
            display_color,
            touchpad_settings,
            pointer_settings,
            pen_settings: None,
            touchscreen: None,
            touchpad_gesture_profiles: None,
            desktop_pointer_behavior,
            dock_presentation,
            dock_preferences,
            application_menus: None,
            dock_system_status: None,
            shield_status: None,
            shield_settings_receiver: None,
            shield_settings_controller: None,
            shield_preferences: None,
            shield_page_session: None,
            shield_settings_page: None,
            shield_services: None,
            last_shield_status: None,
            dock_favorites: None,
            applications: None,
            network_monitor: None,
            bluetooth_monitor: None,
            bluetooth_inventory_monitor: None,
            bluetooth_commands: None,
            completed_bluetooth_commands: VecDeque::new(),
            bluetooth_pairing_broker: None,
            bluetooth_service_permissions: None,
            bluetooth_pairing_agent: None,
            dock_windows: None,
            tiling_settings,
            reduced_motion: false,
            reduced_transparency: false,
            accessibility_updates: None,
            appearance_controller: None,
            pending_desktop_interactions: VecDeque::new(),
            desktop_selection: DesktopSelectionController::default(),
            power_confirmation: PowerConfirmationController::default(),
            locale_preference: LocalePreferenceController::default(),
            active_locale: ActiveLocaleController::default(),
            power_request_receiver: None,
            pending_power_request: None,
            power_confirmation_handle: None,
            power_result_receiver: None,
            last_power_result: None,
            power_confirmation_in_progress: false,
            text_insertion_controller: None,
            pending_text_insertions: VecDeque::new(),
            text_services: TextServices::new(),
            font_catalog_monitor: None,
            font_descriptor_preparer: None,
            desktop_bus: None,
            appearance_manager: None,
            clipboard_service: None,
            clipboard_ipc: None,
            notifications: None,
            notification_toasts: None,
            notification_bus: None,
            push_bus: None,
            notification_center: None,
            quick_tiles: None,
            quick_sliders: None,
            hardware_keys: None,
            notification_settings: None,
            clipboard_history: None,
            clipboard_panel: None,
            pending_history_pastes: VecDeque::new(),
            permission_broker: None,
            permission_administration: None,
            permission_session_id: None,
            permission_session_removed_events: None,
            permission_session_removed: false,
            permission_session_ended: false,
            permission_cleanup_retry_at: None,
            permission_consent: None,
            permission_consent_adapter: None,
            permission_consent_presentation: None,
            pending_permission_consents: VecDeque::new(),
            emoji_recents_controller: None,
            keyboard_layout_manager: None,
            display_name: None,
            keyboard_shortcuts: None,
            keyboard_layout_results: None,
        };
        runtime.publish_dock_style();
        runtime
    }
}

impl Default for ShellRuntime {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
#[path = "../tests/unit/runtime_power_result_tests.rs"]
mod power_result_tests;
