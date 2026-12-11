// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2026 Alessandro Ceccarelli
//
// Shell runtime management.

use std::{
    collections::VecDeque,
    sync::mpsc::{self, Receiver, RecvTimeoutError},
    time::{Duration, Instant},
};

use crate::input_method::InputMethodClient;
use crate::locale_preferences_store::LocalePreferencesStore;
use aurea_clipboard::ClipboardService;
use aurea_desktop_api::clipboard::{
    ClipboardClientEvent, ClipboardClientId, ClipboardError, ClipboardPermission,
};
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
    PointerSettings, PointerSettingsController, TouchpadSettings, TouchpadSettingsController,
    desktop_pointer_behavior_channel, pointer_settings_channel, touchpad_settings_channel,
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

/// Owns the runtime and desktop session lifecycles.
pub struct ShellRuntime {
    lifecycle: ShellLifecycle,
    session: DesktopSession,
    desktop: DesktopState,
    display_color: DisplayColorController,
    touchpad_settings: TouchpadSettingsController,
    pointer_settings: PointerSettingsController,
    desktop_pointer_behavior: DesktopPointerBehaviorController,
    dock_presentation: DockPresentationController,
    tiling_settings: TilingSettingsController,
    reduced_motion: bool,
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
    input_method_client: Option<InputMethodClient>,
    text_insertion_controller: Option<TextInsertionController>,
    pending_text_insertions: VecDeque<(String, Instant, TextInsertionResponse)>,
    text_services: TextServices,
    clipboard_service: Option<Arc<ClipboardService>>,
    emoji_recents_controller:
        Option<aurea_desktop_api::desktop_interaction::EmojiPickerRecentsController>,
}

impl ShellRuntime {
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
        let _ = dock_presentation.set_style(DockPresentationStyle::default());
        let entrance = resolve_motion(MotionRole::Entrance, ColorScheme::Light, false)
            .expect("canonical AureaOS entrance motion must resolve");
        let exit = resolve_motion(MotionRole::Exit, ColorScheme::Light, false)
            .expect("canonical AureaOS exit motion must resolve");
        let _ = dock_presentation.set_motion_policy(entrance, exit);
        Self {
            lifecycle: ShellLifecycle::new(),
            session: DesktopSession::new(),
            desktop: DesktopState::default(),
            display_color,
            touchpad_settings,
            pointer_settings,
            desktop_pointer_behavior,
            dock_presentation,
            tiling_settings,
            reduced_motion: false,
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
            input_method_client: None,
            text_insertion_controller: None,
            pending_text_insertions: VecDeque::new(),
            text_services: TextServices::new(),
            clipboard_service: None,
            emoji_recents_controller: None,
        }
    }

    /// Attaches the one session-wide clipboard provider.
    pub(crate) fn attach_clipboard_service(&mut self, service: Arc<ClipboardService>) {
        self.clipboard_service = Some(service);
    }

    /// Returns the shared clipboard provider handle for trusted Shell clients.
    pub fn clipboard_service(&self) -> Option<Arc<ClipboardService>> {
        self.clipboard_service.as_ref().map(Arc::clone)
    }

    /// Subscribes to clipboard client lifecycle and permission changes.
    ///
    /// The Shell can use this stream to present per-application clipboard
    /// permission controls without exposing the provider to client processes.
    pub fn subscribe_clipboard_client_events(
        &self,
    ) -> Option<std::sync::mpsc::Receiver<ClipboardClientEvent>> {
        self.clipboard_service
            .as_ref()
            .map(|service| service.subscribe_client_events())
    }

    /// Returns one application's current clipboard grants to trusted Shell UI.
    pub fn clipboard_client_permissions(
        &self,
        client: ClipboardClientId,
    ) -> Result<(ClipboardPermission, ClipboardPermission), ClipboardError> {
        let service = self
            .clipboard_service
            .as_ref()
            .ok_or(ClipboardError::ProviderUnavailable)?;
        aurea_desktop_api::clipboard::ClipboardProvider::client_permissions(
            service.as_ref(),
            client,
        )
    }

    /// Updates one application's clipboard grants from trusted Shell UI.
    pub fn set_clipboard_client_permissions(
        &self,
        client: ClipboardClientId,
        read: ClipboardPermission,
        write: ClipboardPermission,
    ) -> Result<bool, ClipboardError> {
        let service = self
            .clipboard_service
            .as_ref()
            .ok_or(ClipboardError::ProviderUnavailable)?;
        aurea_desktop_api::clipboard::ClipboardProvider::set_client_permissions(
            service.as_ref(),
            client,
            read,
            write,
        )
    }

    /// Shares the process-wide text provider with this Shell runtime.
    pub(crate) fn attach_text_services(&mut self, services: TextServices) {
        self.text_services = services;
        if let Some(controller) = &self.emoji_recents_controller {
            controller.set_entries(self.text_services.emoji().recent());
        }
    }

    /// Attaches the compositor-owned text insertion capability.
    pub(crate) fn attach_text_insertion_controller(&mut self, controller: TextInsertionController) {
        self.text_insertion_controller = Some(controller);
    }

    /// Connects the shared recent-emoji projection to the compositor.
    pub(crate) fn attach_emoji_recents_controller(
        &mut self,
        controller: aurea_desktop_api::desktop_interaction::EmojiPickerRecentsController,
    ) {
        controller.set_entries(self.text_services.emoji().recent());
        self.emoji_recents_controller = Some(controller);
    }

    /// Attaches the compositor-authorized input-method client to this Shell session.
    pub(crate) fn attach_input_method_client(&mut self, client: InputMethodClient) {
        self.input_method_client = Some(client);
    }

    /// Commits text selected by a native Shell input panel to the focused text input.
    ///
    /// The input-method protocol rejects this operation while no application
    /// text input is active. The caller must not fall back to synthetic keys or
    /// implicit clipboard insertion.
    pub fn commit_text_from_input_panel(
        &mut self,
        request: &TextInsertionRequest,
    ) -> TextInsertionOutcome {
        let outcome = self
            .input_method_client
            .as_ref()
            .map(|client| client.commit_text(request))
            .unwrap_or(TextInsertionOutcome::Unavailable);
        if outcome == TextInsertionOutcome::Accepted {
            if let Err(error) = self.text_services.emoji().record_accepted(request.text()) {
                eprintln!("AureaOS: unable to persist Emoji Picker recent item: {error}");
            }
            if let Some(controller) = &self.emoji_recents_controller {
                controller.set_entries(self.text_services.emoji().recent());
            }
        }
        outcome
    }

    /// Returns recently inserted emoji, most recent first.
    pub fn recent_emojis(&self) -> Vec<String> {
        self.text_services.emoji().recent()
    }

    /// Stops the private protocol client before the compositor display is torn down.
    pub(crate) fn stop_input_method_client(&mut self) {
        self.input_method_client.take();
    }

    /// Publishes a validated Dock appearance and visibility policy.
    pub fn set_dock_presentation_style(&self, style: DockPresentationStyle) -> bool {
        self.dock_presentation.set_style(style)
    }

    /// Changes the desktop theme and republishes the Dock's shared material.
    pub fn set_desktop_theme(&mut self, theme: DesktopTheme) -> bool {
        self.desktop.theme = theme;
        self.publish_motion_policy();
        self.publish_dock_style()
    }

    /// Applies the session accessibility preference to every Shell transition.
    pub fn set_reduced_motion(&mut self, reduced: bool) -> bool {
        if self.reduced_motion == reduced {
            return false;
        }
        self.reduced_motion = reduced;
        self.publish_motion_policy();
        true
    }

    fn publish_motion_policy(&self) {
        let scheme = match self.desktop.theme {
            DesktopTheme::Light => ColorScheme::Light,
            DesktopTheme::Dark => ColorScheme::Dark,
        };
        let entrance = resolve_motion(MotionRole::Entrance, scheme, self.reduced_motion)
            .expect("canonical AureaOS entrance motion must resolve");
        let exit = resolve_motion(MotionRole::Exit, scheme, self.reduced_motion)
            .expect("canonical AureaOS exit motion must resolve");
        let _ = self.dock_presentation.set_motion_policy(entrance, exit);
    }

    /// Changes the Dock visibility mode and republishes its presentation policy.
    pub fn set_dock_mode(&mut self, mode: DockMode) -> bool {
        self.desktop.dock.set_mode(mode);
        if mode == DockMode::AutoHide {
            self.dock_presentation.set_dock_visible(false);
        } else {
            self.dock_presentation.set_dock_visible(true);
        }
        self.publish_dock_style()
    }

    fn publish_dock_style(&self) -> bool {
        let appearance = self.desktop.dock_appearance();
        let mode = match self.desktop.dock.mode() {
            DockMode::Intelligent => DockPresentationMode::Intelligent,
            DockMode::AlwaysVisible => DockPresentationMode::AlwaysVisible,
            DockMode::AutoHide => DockPresentationMode::AutoHide,
        };
        self.dock_presentation.set_style(DockPresentationStyle {
            mode,
            surface_rgb: appearance.surface_rgb,
            surface_opacity: appearance.surface_opacity,
            border_rgb: appearance.border_rgb,
            text_rgb: appearance.text_rgb,
            corner_radius: appearance.corner_radius,
            surface_height: appearance.surface_height,
            launcher_mark_size: appearance.launcher_mark_height,
            launcher_mark_overhang: appearance.launcher_mark_overhang,
            bottom_inset: appearance.bottom_inset,
        })
    }

    /// Publishes the effective Night Light preference to the compositor.
    ///
    /// The scheduler supplies whether the selected schedule is currently
    /// active. Manual mode ignores that value.
    pub fn update_night_light(&mut self, schedule_active: bool) {
        let adjustment = self.desktop.night_light.display_adjustment(schedule_active);
        self.display_color.set_adjustment(adjustment);
    }

    /// Sets Night Light preferences and publishes the resulting display policy.
    pub fn set_night_light(&mut self, state: NightLightState, schedule_active: bool) {
        self.desktop.night_light = state;
        self.update_night_light(schedule_active);
    }

    /// Requests a live profile update for one connected touchpad.
    pub fn set_touchpad_settings(&self, device: InputDeviceId, settings: TouchpadSettings) -> bool {
        self.touchpad_settings.set(device, settings).is_ok()
    }

    /// Requests a live profile update for one connected mouse.
    pub fn set_pointer_settings(&self, device: InputDeviceId, settings: PointerSettings) -> bool {
        self.pointer_settings.set(device, settings).is_ok()
    }

    /// Requests a live update to global desktop pointer behavior preferences.
    pub fn set_desktop_pointer_behavior(&self, settings: DesktopPointerBehaviorSettings) -> bool {
        self.desktop_pointer_behavior.set(settings).is_ok()
    }

    /// Publishes one workspace's tiling preferences to the compositor.
    pub fn set_workspace_tiling_settings(
        &self,
        workspace: usize,
        settings: WorkspaceTilingSettings,
    ) -> bool {
        self.tiling_settings.set_workspace(workspace, settings)
    }

    /// Returns the current tiling preferences for all workspaces.
    pub fn workspace_tiling_settings(&self) -> [WorkspaceTilingSettings; 4] {
        self.tiling_settings.snapshot()
    }

    /// Returns the independent Snap and per-workspace automatic-Tiling preferences.
    pub fn window_management_preferences(
        &self,
    ) -> aurea_desktop_api::window_management::WindowManagementPreferences {
        self.tiling_settings.window_management().snapshot()
    }

    /// Enables or disables explicit Snap placement helpers.
    pub fn set_snap_enabled(&self, enabled: bool) {
        self.tiling_settings
            .window_management()
            .set_snap_enabled(enabled);
    }

    /// Enables or disables automatic Tiling for one workspace without
    /// changing its stored layout mode, axis, ratio or gap.
    pub fn set_automatic_tiling_enabled(&self, workspace: usize, enabled: bool) -> bool {
        self.tiling_settings
            .window_management()
            .set_automatic_tiling_enabled(workspace, enabled)
    }

    /// Returns the latest effective display adjustment.
    pub fn display_color_adjustment(&self) -> DisplayColorAdjustment {
        self.display_color.adjustment()
    }

    /// Starts the runtime and activates the desktop session.
    ///
    /// If session activation fails, the runtime lifecycle is rolled back.
    pub fn start(&mut self) -> Result<(), ShellError> {
        self.lifecycle.start()?;

        if let Err(error) = self.session.activate() {
            self.lifecycle.stop()?;
            return Err(error);
        }

        Ok(())
    }

    /// Runs the event loop until shutdown is requested or the channel closes.
    pub fn run_event_loop(&mut self, receiver: Receiver<ShellEvent>) -> Result<(), ShellError> {
        let (_sender, interactions) =
            aurea_desktop_api::desktop_interaction::desktop_interaction_channel();
        self.run_event_loop_with_interactions(receiver, interactions)
    }

    /// Runs the shell loop while also receiving compositor-originated actions.
    pub fn run_event_loop_with_interactions(
        &mut self,
        receiver: Receiver<ShellEvent>,
        interactions: DesktopInteractionReceiver,
    ) -> Result<(), ShellError> {
        self.desktop_selection = interactions.selection_controller();
        self.power_confirmation = interactions.power_confirmation_controller();
        self.locale_preference = interactions.locale_preference_controller();
        self.active_locale = interactions.active_locale_controller();
        self.active_locale
            .set(self.desktop.settings.locale().language_tag());

        while self.state() == ShellState::Running {
            match receiver.recv_timeout(Duration::from_millis(50)) {
                Ok(event) => self.handle_event(event)?,
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => self.stop()?,
            }

            self.receive_power_requests();
            self.receive_power_result();
            self.publish_power_confirmation();

            while let Ok(interaction) = interactions.try_recv() {
                self.handle_desktop_interaction(interaction);
            }
            self.poll_text_insertion_results();
        }

        Ok(())
    }

    /// Publishes only the semantic power action and lifecycle state to the compositor.
    fn publish_power_confirmation(&self) {
        let presentation =
            self.pending_power_request
                .as_ref()
                .map(|request| PowerConfirmationPresentation {
                    action: request.action,
                    state: request.state,
                });
        self.power_confirmation.set(presentation);
    }

    /// Attaches the in-process Power1 inbox and retains its private Shell capability.
    pub fn attach_power_service(
        &mut self,
        receiver: Receiver<PowerRequestSnapshot>,
        handle: ShellConfirmationHandle<LogindBackend>,
    ) {
        self.power_request_receiver = Some(receiver);
        self.power_confirmation_handle = Some(handle);
    }

    /// Returns the request currently awaiting a visible Shell confirmation surface.
    pub fn pending_power_request(&self) -> Option<&PowerRequestSnapshot> {
        self.pending_power_request.as_ref()
    }

    /// Reports whether a confirmed transition is still being processed.
    pub fn power_confirmation_in_progress(&self) -> bool {
        self.power_confirmation_in_progress
    }

    /// Explicitly approves the pending request on a worker thread.
    /// This method is invoked only by the compositor's explicit confirmation control.
    pub fn confirm_pending_power_request(&mut self) -> Result<(), String> {
        if self.power_confirmation_in_progress {
            return Err("A power transition is already being processed".into());
        }
        let request_id = self
            .pending_power_request
            .as_ref()
            .filter(|request| {
                request.state == aurea_desktop_api::power::PowerRequestState::AwaitingConfirmation
            })
            .map(|request| request.id.clone())
            .ok_or_else(|| "There is no pending power request to confirm".to_string())?;
        let handle = self
            .power_confirmation_handle
            .as_ref()
            .cloned()
            .ok_or_else(|| "The trusted Shell power capability is unavailable".to_string())?;
        let (sender, receiver) = mpsc::channel();
        std::thread::Builder::new()
            .name("aurea-power-confirm".into())
            .spawn(move || {
                let _ = sender.send(handle.confirm_request(&request_id));
            })
            .map_err(|error| format!("Unable to start power worker: {error}"))?;
        self.power_result_receiver = Some(receiver);
        self.power_confirmation_in_progress = true;
        Ok(())
    }

    /// Cancels the pending request without invoking the platform backend.
    pub fn cancel_pending_power_request(&mut self) -> Result<(), String> {
        if self.power_confirmation_in_progress {
            return Err("A confirmed power transition cannot be cancelled here".into());
        }
        let request_id = self
            .pending_power_request
            .as_ref()
            .map(|request| request.id.clone())
            .ok_or_else(|| "There is no pending power request to cancel".to_string())?;
        let handle = self
            .power_confirmation_handle
            .as_ref()
            .ok_or_else(|| "The trusted Shell power capability is unavailable".to_string())?;
        let result = handle
            .cancel_request(&request_id)
            .map_err(|error| error.to_string())?;
        self.pending_power_request = Some(result);
        self.desktop.panels.close();
        Ok(())
    }

    /// Retrieves the last completed platform result for presentation by Shell UI.
    pub fn take_power_result(&mut self) -> Option<Result<PowerRequestSnapshot, PowerManagerError>> {
        self.last_power_result.take()
    }

    fn receive_power_result(&mut self) {
        let Some(receiver) = &self.power_result_receiver else {
            return;
        };
        match receiver.try_recv() {
            Ok(result) => {
                self.power_confirmation_in_progress = false;
                match &result {
                    Ok(snapshot) => {
                        self.pending_power_request = Some(snapshot.clone());
                        // A rejected operation must remain visible. Closing the
                        // panel here made logind/Polkit failures look like a
                        // successful click with no explanation.
                        if matches!(
                            snapshot.state,
                            aurea_desktop_api::power::PowerRequestState::Accepted
                                | aurea_desktop_api::power::PowerRequestState::Cancelled
                        ) {
                            self.desktop.panels.close();
                        } else {
                            self.desktop.panels.show(DesktopPanel::PowerConfirmation);
                        }
                    }
                    Err(error) => {
                        if let Some(request) = self.pending_power_request.as_mut() {
                            request.state = aurea_desktop_api::power::PowerRequestState::Failed;
                            request.detail = format!("Power operation failed: {error}");
                        }
                        self.desktop.panels.show(DesktopPanel::PowerConfirmation);
                    }
                }
                self.last_power_result = Some(result);
                self.power_result_receiver = None;
            }
            Err(mpsc::TryRecvError::Disconnected) => {
                self.power_confirmation_in_progress = false;
                if let Some(request) = self.pending_power_request.as_mut() {
                    request.state = aurea_desktop_api::power::PowerRequestState::Failed;
                    request.detail = "Power worker stopped before returning a result".into();
                }
                self.desktop.panels.show(DesktopPanel::PowerConfirmation);
                self.power_result_receiver = None;
            }
            Err(mpsc::TryRecvError::Empty) => {}
        }
    }

    fn receive_power_requests(&mut self) {
        if let Some(receiver) = &self.power_request_receiver {
            while let Ok(request) = receiver.try_recv() {
                self.pending_power_request = Some(request);
                self.desktop.panels.show(DesktopPanel::PowerConfirmation);
            }
        }
    }

    /// Collects asynchronous compositor replies and updates recents only after delivery.
    fn poll_text_insertion_results(&mut self) {
        let mut pending = VecDeque::new();
        while let Some((glyph, submitted_at, response)) = self.pending_text_insertions.pop_front() {
            if submitted_at.elapsed() >= Duration::from_secs(2) {
                drop(response);
                eprintln!("AureaOS: compositor text insertion timed out; request cancelled");
                continue;
            }

            match response.try_recv() {
                Ok(TextInsertionOutcome::Accepted) => {
                    if let Err(error) = self.text_services.emoji().record_accepted(&glyph) {
                        eprintln!("AureaOS: unable to persist Emoji Picker recent item: {error}");
                    }
                    if let Some(controller) = &self.emoji_recents_controller {
                        controller.set_entries(self.text_services.emoji().recent());
                    }
                }
                Ok(outcome) => {
                    eprintln!("AureaOS: Emoji Picker text insertion failed: {outcome:?}");
                }
                Err(mpsc::TryRecvError::Empty) => {
                    pending.push_back((glyph, submitted_at, response))
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    eprintln!("AureaOS: compositor closed a pending text insertion response");
                }
            }
        }
        self.pending_text_insertions = pending;
    }

    /// Applies shell-owned state changes and retains presentation actions.
    ///
    /// Workspace changes arrive with the compositor's authoritative index,
    /// regardless of whether a gesture or keyboard shortcut initiated them.
    pub fn handle_desktop_interaction(&mut self, interaction: DesktopInteraction) {
        match interaction {
            DesktopInteraction::WorkspaceChanged { index } => {
                self.desktop.workspaces.switch_to(index);
            }
            DesktopInteraction::ShowOverview => {
                self.desktop.panels.show(DesktopPanel::Overview);
            }
            DesktopInteraction::ShowAppExpose => {
                self.desktop.panels.show(DesktopPanel::AppExpose);
            }
            DesktopInteraction::ShowSnapLayouts => {
                self.desktop.panels.show(DesktopPanel::SnapLayouts);
            }
            DesktopInteraction::ShowContextMenu { position } => {
                self.desktop.panels.show_context_menu(position);
            }
            DesktopInteraction::SetLocale { ref language_tag } => {
                let result = self.apply_locale_tag(language_tag);
                if let Err(error) = &result {
                    eprintln!("AureaOS: {error}");
                }
                self.locale_preference
                    .complete(language_tag.clone(), result);
            }
            DesktopInteraction::OpenSystemSettings => {
                self.desktop.launcher.close();
                self.desktop.settings.open();
                self.desktop.panels.show(DesktopPanel::SystemSettings);
            }
            DesktopInteraction::DismissActivePanel => {
                self.desktop.panels.close();
            }
            DesktopInteraction::ToggleLauncher => {
                self.desktop.toggle_launcher();
            }
            DesktopInteraction::ToggleEmojiPicker => {
                if self.desktop.panels.active() == Some(DesktopPanel::EmojiPicker) {
                    self.desktop.panels.close();
                } else {
                    self.desktop.launcher.close();
                    self.desktop.panels.show(DesktopPanel::EmojiPicker);
                }
            }
            DesktopInteraction::CommitInputText {
                ref selection,
                target,
            } => {
                // A queued selection becomes stale when the user dismisses
                // the picker before the Shell drains the interaction channel.
                if self.desktop.panels.active() == Some(DesktopPanel::EmojiPicker) {
                    match TextInsertionRequest::new(selection.glyph()) {
                        Ok(request) => {
                            let Some(controller) = self.text_insertion_controller.clone() else {
                                eprintln!(
                                    "AureaOS: compositor text insertion service is unavailable"
                                );
                                return;
                            };
                            if self.pending_text_insertions.len() >= MAX_PENDING_TEXT_INSERTIONS {
                                eprintln!("AureaOS: too many pending text insertion requests");
                                return;
                            }
                            let glyph = request.text().to_owned();
                            match controller.submit(request, target) {
                                Ok(response) => {
                                    self.pending_text_insertions.push_back((
                                        glyph,
                                        Instant::now(),
                                        response,
                                    ));
                                }
                                Err(outcome) => {
                                    eprintln!(
                                        "AureaOS: Emoji Picker text insertion could not be queued: {outcome:?}"
                                    );
                                }
                            }
                        }
                        Err(error) => {
                            eprintln!("AureaOS: invalid text insertion request: {error:?}")
                        }
                    }
                }
            }
            DesktopInteraction::ConfirmPowerRequest => {
                if let Err(error) = self.confirm_pending_power_request() {
                    eprintln!("AureaOS: power confirmation failed: {error}");
                }
            }
            DesktopInteraction::CancelPowerRequest => {
                if let Err(error) = self.cancel_pending_power_request() {
                    eprintln!("AureaOS: power cancellation failed: {error}");
                }
            }
            DesktopInteraction::PowerActionRequested { action } => {
                self.desktop.dismiss_panels();
                match self.power_confirmation_handle.as_ref() {
                    Some(handle) => match handle.request_action(action) {
                        Ok(request) => {
                            self.pending_power_request = Some(request);
                            self.desktop.panels.show(DesktopPanel::PowerConfirmation);
                        }
                        Err(error) => {
                            eprintln!("AureaOS: unable to create {:?} request: {error}", action);
                        }
                    },
                    None => {
                        eprintln!(
                            "AureaOS: Power1 is unavailable; {:?} was not executed",
                            action
                        );
                    }
                }
            }
            DesktopInteraction::DismissContextMenu => {
                self.desktop.panels.close_context_menu();
            }
            DesktopInteraction::ContextMenuCommandSelected { command } => {
                self.desktop.panels.close_context_menu();
                match command {
                    aurea_desktop_api::desktop::DesktopContextMenuCommand::OpenDisplaySettings => {
                        self.desktop
                            .settings
                            .open_category(crate::desktop::SettingsCategory::DisplayVideo);
                        self.desktop.panels.show(DesktopPanel::SystemSettings);
                    }
                    aurea_desktop_api::desktop::DesktopContextMenuCommand::OpenPersonalization => {
                        self.desktop
                            .settings
                            .open_category(crate::desktop::SettingsCategory::Appearance);
                        self.desktop.panels.show(DesktopPanel::SystemSettings);
                    }
                    _ => {
                        // Filesystem commands remain queued for their owning desktop service.
                    }
                }
            }
            DesktopInteraction::DesktopItemSelected { ref id } => {
                self.desktop.select_item(id.clone());
                self.desktop_selection.set_selected_item(Some(id.clone()));
            }
            DesktopInteraction::DesktopSelectionCleared => {
                self.desktop.clear_item_selection();
                self.desktop_selection.set_selected_item(None);
            }
            DesktopInteraction::DesktopItemActivated { .. } => {
                // Activation is retained for the desktop/file service consumer.
                // Launching is deliberately not inferred by the shell runtime.
            }
        }

        if self.pending_desktop_interactions.len() == MAX_PENDING_DESKTOP_INTERACTIONS {
            self.pending_desktop_interactions.pop_front();
        }
        self.dock_presentation
            .set_launcher_open(self.desktop.launcher.is_open());

        self.pending_desktop_interactions.push_back(interaction);
    }

    /// Retrieves the next semantic desktop action received from the compositor.
    pub fn take_desktop_interaction(&mut self) -> Option<DesktopInteraction> {
        self.pending_desktop_interactions.pop_front()
    }

    /// Dispatches an event and executes the resulting runtime command.
    pub fn handle_event(&mut self, event: ShellEvent) -> Result<(), ShellError> {
        match dispatcher::dispatch(event) {
            RuntimeCommand::LockSession => self.session.lock(),
            RuntimeCommand::UnlockSession => self.session.unlock(),
            RuntimeCommand::Shutdown => self.stop(),
        }
    }

    /// Stops the desktop session and then the runtime.
    pub fn stop(&mut self) -> Result<(), ShellError> {
        match self.session.state() {
            SessionState::Active | SessionState::Locked => {
                self.session.stop()?;
                self.session.finish_stop()?;
            }
            SessionState::Stopping => {
                self.session.finish_stop()?;
            }
            SessionState::Stopped => {}
            SessionState::Starting => {
                return Err(ShellError::InvalidLifecycleTransition(
                    "Session cannot stop before activation",
                ));
            }
        }

        // Dropping pending responses cancels requests that have not yet been delivered.
        self.pending_text_insertions.clear();
        self.lifecycle.stop()
    }

    /// Updates the desktop Trash artwork state from the system Trash service.
    ///
    /// The caller owns filesystem monitoring and maps its service snapshot to
    /// the shell's semantic Empty/PartiallyFull/Full state.
    pub fn set_trash_contents(&mut self, state: crate::desktop::TrashContentsState) {
        self.desktop.set_trash_contents(state);
    }

    /// Applies and persists a user-selected interface language.
    ///
    /// This is the stable Shell entry point for the future macOS-style Settings
    /// language control. It deliberately does not touch keyboard layout state.
    pub fn set_locale_preference(&mut self, locale: Locale) -> std::io::Result<()> {
        LocalePreferencesStore::new()?.save(locale)?;
        self.desktop.settings.set_locale(locale);
        self.active_locale.set(locale.language_tag());
        Ok(())
    }

    /// Applies a locale received from a semantic desktop interaction.
    ///
    /// This small boundary is also the future Settings-panel integration point.
    pub fn apply_locale_tag(&mut self, language_tag: &str) -> Result<(), String> {
        let locale = Locale::from_language_tag(language_tag);
        if locale.language_tag() != language_tag {
            return Err(format!("unsupported AureaOS locale: {language_tag}"));
        }
        self.set_locale_preference(locale)
            .map_err(|error| format!("unable to persist locale preference: {error}"))
    }

    /// Returns the current desktop presentation state.
    pub fn desktop_state(&self) -> &DesktopState {
        &self.desktop
    }

    /// Returns mutable desktop presentation state.
    ///
    /// Call update_night_light after changing Night Light preferences.
    pub fn desktop_state_mut(&mut self) -> &mut DesktopState {
        &mut self.desktop
    }

    /// Closes any transient desktop surface currently requested.
    pub fn dismiss_desktop_panel(&mut self) {
        self.desktop.panels.close();
    }

    /// Returns the current runtime state.
    pub fn state(&self) -> ShellState {
        self.lifecycle.state()
    }

    /// Returns the current desktop session state.
    pub fn session_state(&self) -> SessionState {
        self.session.state()
    }
}

impl Default for ShellRuntime {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod power_result_tests {
    use super::*;
    use aurea_desktop_api::power::{PowerAction, PowerRequestState};

    fn request(state: PowerRequestState) -> PowerRequestSnapshot {
        PowerRequestSnapshot {
            id: "power-test-1".into(),
            action: PowerAction::Shutdown,
            state,
            detail: "test".into(),
        }
    }

    #[test]
    fn failed_platform_result_remains_visible_in_confirmation_state() {
        let mut runtime = ShellRuntime::new();
        let (sender, receiver) = mpsc::channel();
        sender.send(Ok(request(PowerRequestState::Failed))).unwrap();
        runtime.power_result_receiver = Some(receiver);
        runtime.pending_power_request = Some(request(PowerRequestState::Processing));
        runtime.power_confirmation_in_progress = true;

        runtime.receive_power_result();

        assert!(!runtime.power_confirmation_in_progress());
        assert_eq!(
            runtime.pending_power_request().map(|request| request.state),
            Some(PowerRequestState::Failed)
        );
        assert_eq!(
            runtime.take_power_result().unwrap().unwrap().state,
            PowerRequestState::Failed
        );
    }

    #[test]
    fn disconnected_power_worker_is_reported_as_failed() {
        let mut runtime = ShellRuntime::new();
        let (sender, receiver) = mpsc::channel();
        drop(sender);
        runtime.power_result_receiver = Some(receiver);
        runtime.pending_power_request = Some(request(PowerRequestState::Processing));
        runtime.power_confirmation_in_progress = true;

        runtime.receive_power_result();

        assert!(!runtime.power_confirmation_in_progress());
        assert_eq!(
            runtime.pending_power_request().map(|request| request.state),
            Some(PowerRequestState::Failed)
        );
        assert!(runtime.take_power_result().is_none());
    }
}
