// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Wayland server runtime and Calloop event loop execution.

use std::{
    io,
    sync::atomic::{AtomicBool, Ordering},
    time::Duration,
};

use aurea_desktop_api::input::{
    desktop_pointer_behavior_channel, pen_settings_channel, pointer_settings_channel,
    touchpad_gesture_profile_channel, touchpad_settings_channel,
};
use aurea_desktop_api::text_services::TextInsertionReceiver;
use aurea_desktop_api::{
    desktop::DockPresentationController,
    desktop_interaction::desktop_interaction_channel,
    display::DisplayColorController,
    input::keyboard::{KeyboardLayoutChange, KeyboardLayoutManager},
    keyboard::KeyboardLayoutId,
    tiling::TilingSettingsController,
};
#[cfg(feature = "drm")]
use aurea_desktop_api::{
    desktop_interaction::DesktopInteractionSender,
    input::{
        DesktopPointerBehaviorCommand, PenSettingsCommand, PointerSettingsCommand,
        TouchpadGestureProfileCommand, TouchpadSettingsCommand, TouchscreenCommand,
    },
};
#[cfg(feature = "drm")]
use aurea_input_linux::{XkbKeymap, compile_xkb_keymap};
use calloop::EventLoop;
#[cfg(feature = "drm")]
use std::sync::mpsc::Receiver;

#[cfg(feature = "drm")]
use crate::drm::{DrmSession, device::DrmDevice};

use super::state::WaylandState;

#[cfg(feature = "drm")]
use super::session;

/// Owns the Wayland display state and its Calloop event loop.
pub struct WaylandServer {
    event_loop: EventLoop<'static, WaylandState>,
    state: WaylandState,
    /// Optional AureaOS layout-service subscription, consumed only by the Calloop thread.
    keyboard_layout_changes: Option<Receiver<KeyboardLayoutChange>>,
    keyboard_layout_manager: Option<std::sync::Arc<dyn KeyboardLayoutManager>>,
}

impl WaylandServer {
    /// Creates a server bound to the requested Wayland socket name.
    ///
    /// This constructor does not require a native DRM session.
    pub fn new(socket_name: &str) -> io::Result<Self> {
        Self::new_with_display_color(socket_name, DisplayColorController::new())
    }

    /// Creates a server with a shared display color policy channel.
    pub fn new_with_display_color(
        socket_name: &str,
        display_color: DisplayColorController,
    ) -> io::Result<Self> {
        let (interactions, _receiver) = desktop_interaction_channel();
        let (_touchpad_controller, touchpad_settings) = touchpad_settings_channel();
        let (_gesture_controller, touchpad_gesture_profiles) = touchpad_gesture_profile_channel();
        let (_pointer_controller, pointer_settings) = pointer_settings_channel();
        let (_pen_controller, pen_settings) = pen_settings_channel();
        let (_touchscreen_controller, touchscreen) =
            aurea_desktop_api::input::touchscreen_channel();
        let (_desktop_pointer_behavior_controller, desktop_pointer_behavior) =
            desktop_pointer_behavior_channel();
        #[cfg(feature = "drm")]
        let parts = super::builder::build(
            socket_name,
            None,
            None,
            display_color,
            DockPresentationController::new(),
            aurea_desktop_api::desktop::DockWindowsController::default(),
            aurea_desktop_api::desktop::DockPreviewController::default(),
            aurea_desktop_api::desktop::DockSystemStatusController::default(),
            aurea_desktop_api::desktop::DockFavoritesController::default(),
            aurea_desktop_api::desktop::DesktopApplicationsController::default(),
            interactions,
            touchpad_settings,
            touchpad_gesture_profiles,
            pointer_settings,
            pen_settings,
            touchscreen,
            desktop_pointer_behavior,
            TilingSettingsController::default(),
            None,
            None,
            None,
        );

        #[cfg(not(feature = "drm"))]
        let parts = super::builder::build(
            socket_name,
            display_color,
            DockPresentationController::new(),
            aurea_desktop_api::desktop::DockWindowsController::default(),
            aurea_desktop_api::desktop::DockPreviewController::default(),
            aurea_desktop_api::desktop::DockSystemStatusController::default(),
            aurea_desktop_api::desktop::DockFavoritesController::default(),
            aurea_desktop_api::desktop::DesktopApplicationsController::default(),
            interactions,
            touchpad_settings,
            touchpad_gesture_profiles,
            pointer_settings,
            pen_settings,
            touchscreen,
            desktop_pointer_behavior,
            TilingSettingsController::default(),
            None,
            None,
            None,
        );

        let (event_loop, state) = parts?;

        Ok(Self {
            event_loop,
            state,
            keyboard_layout_changes: None,
            keyboard_layout_manager: None,
        })
    }

    /// Creates a server with a native libseat session.
    #[cfg(feature = "drm")]
    pub fn new_with_drm(socket_name: &str) -> io::Result<Self> {
        let drm_session = session::create_session()?;
        let (interactions, _receiver) = desktop_interaction_channel();
        let (_touchpad_controller, touchpad_settings) = touchpad_settings_channel();
        let (_gesture_controller, touchpad_gesture_profiles) = touchpad_gesture_profile_channel();
        let (_pointer_controller, pointer_settings) = pointer_settings_channel();
        let (_pen_controller, pen_settings) = pen_settings_channel();
        let (_touchscreen_controller, touchscreen) =
            aurea_desktop_api::input::touchscreen_channel();
        let (_desktop_pointer_behavior_controller, desktop_pointer_behavior) =
            desktop_pointer_behavior_channel();
        Self::build(
            socket_name,
            Some(drm_session),
            None,
            DisplayColorController::new(),
            DockPresentationController::new(),
            aurea_desktop_api::desktop::DockWindowsController::default(),
            aurea_desktop_api::desktop::DockPreviewController::default(),
            aurea_desktop_api::desktop::DockSystemStatusController::default(),
            aurea_desktop_api::desktop::DockFavoritesController::default(),
            aurea_desktop_api::desktop::DesktopApplicationsController::default(),
            interactions,
            touchpad_settings,
            touchpad_gesture_profiles,
            pointer_settings,
            pen_settings,
            touchscreen,
            desktop_pointer_behavior,
            TilingSettingsController::default(),
            None,
            None,
            None,
        )
    }

    /// Creates a server with a libseat session and the primary GPU for a seat.
    #[cfg(feature = "drm")]
    #[expect(
        clippy::too_many_arguments,
        reason = "This public constructor is the explicit dependency-injection boundary for the compositor session, input services and optional desktop integrations."
    )]
    pub fn new_with_primary_drm(
        socket_name: &str,
        seat: &str,
        display_color: DisplayColorController,
        dock_presentation: DockPresentationController,
        dock_windows: aurea_desktop_api::desktop::DockWindowsController,
        dock_previews: aurea_desktop_api::desktop::DockPreviewController,
        dock_system_status: aurea_desktop_api::desktop::DockSystemStatusController,
        dock_favorites: aurea_desktop_api::desktop::DockFavoritesController,
        applications: aurea_desktop_api::desktop::DesktopApplicationsController,
        interactions: DesktopInteractionSender,
        touchpad_settings: Receiver<TouchpadSettingsCommand>,
        touchpad_gesture_profiles: Receiver<TouchpadGestureProfileCommand>,
        pointer_settings: Receiver<PointerSettingsCommand>,
        pen_settings: Receiver<PenSettingsCommand>,
        touchscreen: Receiver<TouchscreenCommand>,
        desktop_pointer_behavior: Receiver<DesktopPointerBehaviorCommand>,
        tiling_settings: TilingSettingsController,
        text_insertion: TextInsertionReceiver,
        clipboard: std::sync::Arc<dyn aurea_desktop_api::clipboard::ClipboardProvider>,
        wallpaper_preferences_sink: Option<
            std::sync::Arc<dyn aurea_desktop_api::desktop::WallpaperPreferencesSink>,
        >,
    ) -> io::Result<Self> {
        let mut drm_session = session::create_session()?;
        let drm_device = session::open_primary_device(&mut drm_session, seat)?;

        Self::build(
            socket_name,
            Some(drm_session),
            Some(drm_device),
            display_color,
            dock_presentation,
            dock_windows,
            dock_previews,
            dock_system_status,
            dock_favorites,
            applications,
            interactions,
            touchpad_settings,
            touchpad_gesture_profiles,
            pointer_settings,
            pen_settings,
            touchscreen,
            desktop_pointer_behavior,
            tiling_settings,
            Some(text_insertion),
            Some(clipboard),
            wallpaper_preferences_sink,
        )
    }

    /// Creates a server with a native libseat session and an opened DRM device.
    #[cfg(feature = "drm")]
    pub fn new_with_drm_device(socket_name: &str, device_path: &str) -> io::Result<Self> {
        let mut drm_session = session::create_session()?;
        let drm_device = session::open_device(&mut drm_session, device_path)?;

        let (interactions, _receiver) = desktop_interaction_channel();
        let (_touchpad_controller, touchpad_settings) = touchpad_settings_channel();
        let (_gesture_controller, touchpad_gesture_profiles) = touchpad_gesture_profile_channel();
        let (_pointer_controller, pointer_settings) = pointer_settings_channel();
        let (_pen_controller, pen_settings) = pen_settings_channel();
        let (_touchscreen_controller, touchscreen) =
            aurea_desktop_api::input::touchscreen_channel();
        let (_desktop_pointer_behavior_controller, desktop_pointer_behavior) =
            desktop_pointer_behavior_channel();
        Self::build(
            socket_name,
            Some(drm_session),
            Some(drm_device),
            DisplayColorController::new(),
            DockPresentationController::new(),
            aurea_desktop_api::desktop::DockWindowsController::default(),
            aurea_desktop_api::desktop::DockPreviewController::default(),
            aurea_desktop_api::desktop::DockSystemStatusController::default(),
            aurea_desktop_api::desktop::DockFavoritesController::default(),
            aurea_desktop_api::desktop::DesktopApplicationsController::default(),
            interactions,
            touchpad_settings,
            touchpad_gesture_profiles,
            pointer_settings,
            pen_settings,
            touchscreen,
            desktop_pointer_behavior,
            TilingSettingsController::default(),
            None,
            None,
            None,
        )
    }

    /// Returns a cloneable handle for submitting asynchronous display changes.
    #[cfg(feature = "drm")]
    pub fn display_configuration_handle(&self) -> super::DisplayConfigurationHandle {
        self.state.display_configuration_handle.clone()
    }

    /// Returns a thread-safe display service backed by the live DRM/KMS pipeline.
    ///
    /// Callers may use the synchronous DisplayManager contract from a worker
    /// thread. KMS staging, rendering, VBlank completion and Wayland publication
    /// remain serialized by the Calloop event loop.
    #[cfg(feature = "drm")]
    pub fn display_manager(&self) -> super::CompositorDisplayManager {
        self.state
            .display_inventory
            .manager_handle(self.state.display_configuration_handle.clone())
    }

    /// Returns whether the native session is currently active.
    #[cfg(feature = "drm")]
    pub fn session_active(&self) -> bool {
        self.state.session_active
    }

    /// Returns the currently discovered display descriptors.
    ///
    /// The inventory is maintained from the compositor's authoritative output
    /// registry and is available before the event loop starts.
    #[cfg(feature = "drm")]
    pub fn displays(&self) -> Vec<aurea_desktop_api::display::DisplayDescriptor> {
        self.state.display_inventory.snapshot()
    }

    /// Subscribes to display connection and capability changes.
    ///
    /// Events are delivered in inventory reconciliation order. A receiver
    /// created after startup receives future changes, not a replay of the
    /// current inventory; call `displays` first for the initial snapshot.
    #[cfg(feature = "drm")]
    pub fn subscribe_display_events(
        &mut self,
    ) -> std::sync::mpsc::Receiver<aurea_desktop_api::display::DisplayEvent> {
        self.state.display_inventory.subscribe()
    }

    #[cfg(feature = "drm")]
    #[expect(
        clippy::too_many_arguments,
        reason = "This internal constructor forwards the explicit startup dependencies without changing ownership or lifetime boundaries."
    )]
    fn build(
        socket_name: &str,
        drm_session: Option<DrmSession>,
        drm_device: Option<DrmDevice>,
        display_color: DisplayColorController,
        dock_presentation: DockPresentationController,
        dock_windows: aurea_desktop_api::desktop::DockWindowsController,
        dock_previews: aurea_desktop_api::desktop::DockPreviewController,
        dock_system_status: aurea_desktop_api::desktop::DockSystemStatusController,
        dock_favorites: aurea_desktop_api::desktop::DockFavoritesController,
        applications: aurea_desktop_api::desktop::DesktopApplicationsController,
        interactions: DesktopInteractionSender,
        touchpad_settings: Receiver<TouchpadSettingsCommand>,
        touchpad_gesture_profiles: Receiver<TouchpadGestureProfileCommand>,
        pointer_settings: Receiver<PointerSettingsCommand>,
        pen_settings: Receiver<PenSettingsCommand>,
        touchscreen: Receiver<TouchscreenCommand>,
        desktop_pointer_behavior: Receiver<DesktopPointerBehaviorCommand>,
        tiling_settings: TilingSettingsController,
        text_insertion: Option<TextInsertionReceiver>,
        clipboard: Option<std::sync::Arc<dyn aurea_desktop_api::clipboard::ClipboardProvider>>,
        wallpaper_preferences_sink: Option<
            std::sync::Arc<dyn aurea_desktop_api::desktop::WallpaperPreferencesSink>,
        >,
    ) -> io::Result<Self> {
        let (event_loop, state) = super::builder::build(
            socket_name,
            drm_session,
            drm_device,
            display_color,
            dock_presentation,
            dock_windows,
            dock_previews,
            dock_system_status,
            dock_favorites,
            applications,
            interactions,
            touchpad_settings,
            touchpad_gesture_profiles,
            pointer_settings,
            pen_settings,
            touchscreen,
            desktop_pointer_behavior,
            tiling_settings,
            text_insertion,
            clipboard,
            wallpaper_preferences_sink,
        )?;

        Ok(Self {
            event_loop,
            state,
            keyboard_layout_changes: None,
            keyboard_layout_manager: None,
        })
    }

    /// Transfers the private Shell endpoint for the trusted input-method client.
    ///
    /// The matching compositor endpoint is already registered with the Wayland
    /// display and authorized by its exact ClientId. This capability is one-shot.
    pub fn take_trusted_input_method_connection(
        &mut self,
    ) -> Option<std::os::unix::net::UnixStream> {
        self.state.trusted_input_method_connection.take()
    }

    /// Attaches the AureaOS keyboard-layout service change stream.
    ///
    /// The receiver is polled only on the compositor thread. If several selections
    /// arrive between dispatches, only the newest selection is applied.
    pub fn subscribe_keyboard_layout_changes(&mut self, receiver: Receiver<KeyboardLayoutChange>) {
        self.keyboard_layout_changes = Some(receiver);
    }

    /// Rebuilds the native XKB state for every connected physical keyboard.
    ///
    /// Layout changes are applied on the compositor thread, preserving independent
    /// state ownership per device and preventing stale keymaps after Settings changes.
    #[cfg(feature = "drm")]
    fn refresh_native_keyboard_keymaps(&mut self, layout: &KeyboardLayoutId) {
        let devices = self
            .state
            .native_xkb_keyboards
            .keys()
            .copied()
            .collect::<Vec<_>>();
        for device in devices {
            // A layout change must not make a physically held modifier disappear
            // from the per-device XKB machine. Preserve lock state and replay the
            // keys that this physical keyboard still owns before publishing it.
            let locked_modifiers = self
                .state
                .native_xkb_keyboards
                .get(&device)
                .map(aurea_input_linux::XkbKeyboardState::locked_modifier_snapshot)
                .unwrap_or_default();
            let held_keys = self.state.native_keyboard_seat.pressed_for_device(device);
            match compile_xkb_keymap(layout).and_then(XkbKeymap::into_state) {
                Ok(mut keyboard) => {
                    keyboard.restore_locked_modifiers(locked_modifiers);
                    for keycode in held_keys {
                        // Caps Lock and Num Lock are restored from the lock snapshot.
                        // Scroll Lock has no snapshot field, so replay its held press.
                        if matches!(keycode, 58 | 69) {
                            continue;
                        }
                        let _ = keyboard
                            .update_key(keycode, aurea_input_linux::XkbKeyDirection::Pressed);
                    }
                    self.state.native_xkb_keyboards.insert(device, keyboard);
                }
                Err(error) => {
                    self.state.native_xkb_keyboards.remove(&device);
                    tracing::warn!(
                        device_id = device.0,
                        layout = %layout.layout(),
                        ?error,
                        "Could not replace native XKB keymap after layout change"
                    );
                }
            }
        }

        // Rebuild the shared seat keymap as one unit and replay currently held
        // logical keys so a layout switch cannot strand a modifier in the old map.
        let locked_modifiers = self
            .state
            .native_xkb_seat
            .as_ref()
            .map(aurea_input_linux::XkbKeyboardState::locked_modifier_snapshot)
            .unwrap_or_default();
        match compile_xkb_keymap(layout).and_then(XkbKeymap::into_state) {
            Ok(mut seat_keyboard) => {
                seat_keyboard.restore_locked_modifiers(locked_modifiers);
                for keycode in self.state.native_keyboard_seat.pressed_keys() {
                    // Caps Lock and Num Lock are restored from the lock snapshot.
                    // Scroll Lock has no snapshot field, so replay its held press.
                    if matches!(keycode, 58 | 69) {
                        continue;
                    }
                    let _ = seat_keyboard
                        .update_key(keycode, aurea_input_linux::XkbKeyDirection::Pressed);
                }
                self.state.native_xkb_seat = Some(seat_keyboard);
            }
            Err(error) => {
                self.state.native_xkb_seat = None;
                tracing::warn!(
                    layout = %layout.layout(),
                    ?error,
                    "Could not replace shared logical-seat XKB keymap after layout change"
                );
            }
        }
    }

    /// Connects the compositor to the AureaOS-owned keyboard layout manager.
    ///
    /// The current selection is applied immediately; subsequent selections are
    /// consumed by the Calloop thread through the manager's subscription stream.
    pub fn attach_keyboard_layout_manager(
        &mut self,
        manager: std::sync::Arc<dyn KeyboardLayoutManager>,
    ) -> io::Result<()> {
        let selection = manager.active_selection();
        self.set_keyboard_layout(&selection.active)?;
        #[cfg(feature = "drm")]
        self.refresh_native_keyboard_keymaps(&selection.active);
        self.subscribe_keyboard_layout_changes(manager.subscribe());
        self.state
            .compositor
            .attach_keyboard_layout_manager(manager.clone());
        self.keyboard_layout_manager = Some(manager);
        self.refresh_keyboard_layout_settings_snapshot();
        Ok(())
    }

    fn refresh_keyboard_layout_settings_snapshot(&mut self) {
        let Some(manager) = self.keyboard_layout_manager.as_ref() else {
            return;
        };
        let snapshot = aurea_desktop_api::input::keyboard::KeyboardLayoutSettingsSnapshot {
            available: manager.available_layouts(),
            active: Some(manager.active_selection()),
            pending: manager.pending_layouts(),
            suggestions: manager.suggested_layouts(
                std::env::var("LC_ALL")
                    .ok()
                    .filter(|value| !value.is_empty())
                    .or_else(|| {
                        std::env::var("LC_MESSAGES")
                            .ok()
                            .filter(|value| !value.is_empty())
                    })
                    .or_else(|| std::env::var("LANG").ok().filter(|value| !value.is_empty()))
                    .as_deref(),
            ),
            ..Default::default()
        };
        self.state
            .compositor
            .set_keyboard_layout_settings_snapshot(snapshot);
    }

    /// Applies the user's selected keyboard layout before the event loop starts.
    pub fn set_keyboard_layout(&mut self, layout: &KeyboardLayoutId) -> io::Result<()> {
        self.state.compositor.set_keyboard_layout(layout)
    }

    /// Sets the initial desktop Trash artwork state before the event loop starts.
    pub fn set_trash_state(&mut self, state: aurea_desktop_api::desktop::DesktopTrashState) {
        self.state
            .compositor
            .set_trash_state_for_all_workspaces(state);
    }

    /// Sets the initial still-image wallpaper and output fit policy before startup.
    pub fn set_wallpaper(
        &mut self,
        asset: crate::desktop::WallpaperAsset,
        fit_mode: crate::desktop::WallpaperFitMode,
    ) {
        self.state
            .compositor
            .desktop_manager_mut()
            .set_initial_wallpaper_for_all(asset, fit_mode);
    }

    /// Sets independent initial wallpapers for the supplied initial workspaces.
    pub fn set_workspace_wallpapers(
        &mut self,
        wallpapers: Vec<(
            crate::desktop::WallpaperAsset,
            crate::desktop::WallpaperFitMode,
        )>,
    ) {
        if wallpapers.is_empty()
            || wallpapers.len() > crate::window_manager::WorkspaceRegistry::MAX_WORKSPACES
        {
            tracing::warn!(
                count = wallpapers.len(),
                "Ignoring invalid initial workspace wallpaper count"
            );
            return;
        }
        let workspace_count = self.state.compositor.window_manager().workspace_count();
        if wallpapers.len() != workspace_count {
            tracing::warn!(
                stored = wallpapers.len(),
                active = workspace_count,
                "Workspace wallpaper profiles differ from the restored workspace registry; applying the matching prefix"
            );
        }
        let desktop = self.state.compositor.desktop_manager_mut();
        for (workspace, (asset, fit_mode)) in
            wallpapers.into_iter().take(workspace_count).enumerate()
        {
            if !desktop.set_workspace_wallpaper(workspace, asset, fit_mode) {
                tracing::error!(workspace, "Could not restore workspace wallpaper");
            }
        }
    }

    /// Restores stable workspace identities and their active selection before startup.
    pub fn set_workspace_registry(
        &mut self,
        ordered_ids: &[u64],
        active_id: u64,
        next_id: u64,
    ) -> bool {
        self.state
            .compositor
            .restore_workspace_registry(ordered_ids, active_id, next_id)
    }

    /// Restores saved per-workspace tiling preferences after stable IDs are installed.
    pub fn restore_workspace_tiling_preferences(&mut self) -> bool {
        self.state.compositor.restore_workspace_tiling_preferences()
    }

    /// Changes one workspace wallpaper while the server is running.
    pub fn set_workspace_wallpaper(
        &mut self,
        workspace: usize,
        asset: crate::desktop::WallpaperAsset,
        fit_mode: crate::desktop::WallpaperFitMode,
    ) -> bool {
        self.state
            .compositor
            .set_workspace_wallpaper(workspace, asset, fit_mode)
    }

    /// Runs the server until shutdown is requested.
    ///
    /// Smithay and legacy KMS outputs are explicitly disabled before their
    /// GBM and renderer resources are released, both on normal shutdown and when the event loop fails.
    pub fn run(&mut self, shutdown: &AtomicBool) -> io::Result<()> {
        eprintln!(
            "AureaOS compositor: entering Calloop event loop; shutdown_requested={}",
            shutdown.load(Ordering::Acquire)
        );
        #[cfg(feature = "drm")]
        {
            let active_outputs = self
                .state
                .compositor
                .output_manager()
                .registry()
                .iter()
                .filter(|output| output.is_enabled())
                .count();
            let smithay_presenters = self.state.smithay_outputs.iter().count();
            eprintln!(
                "AureaOS compositor: session_active={} discovered_drm_devices={} active_outputs={} smithay_presenters={} output_surface_managers={} gles_backends={}",
                self.state.session_active,
                self.state.udev_device_ids.len(),
                active_outputs,
                smithay_presenters,
                self.state.drm_surfaces.len(),
                self.state.gles_backends.len()
            );
            // Submit the built-in wallpaper to the decode worker before the
            // first event-loop wait. The initial frame can still use the
            // desktop color fallback, then wallpaper completion schedules
            // the replacement frame through poll_wallpaper_decode().
            self.state.compositor.poll_wallpaper_decode();
            self.state.compositor.request_all_output_frames();
        }

        let run_result = (|| {
            #[cfg(feature = "drm")]
            {
                let missing_presenters = self
                    .state
                    .compositor
                    .output_manager()
                    .registry()
                    .iter()
                    .filter(|output| output.is_enabled())
                    .filter(|output| self.state.smithay_outputs.get(output.id()).is_none())
                    .map(|output| output.id().to_string())
                    .collect::<Vec<_>>();
                if !missing_presenters.is_empty() {
                    return Err(io::Error::other(format!(
                        "AureaOS: active Wayland outputs have no Smithay GLES/KMS presenter: {}",
                        missing_presenters.join(", ")
                    )));
                }
            }

            while !shutdown.load(Ordering::Acquire) {
                self.state.compositor.sync_tiling_settings();
                #[cfg(feature = "drm")]
                {
                    let adjustment = self.state.display_color.adjustment();
                    if adjustment != self.state.last_display_color_adjustment {
                        self.state.last_display_color_adjustment = adjustment;
                        self.state.compositor.request_all_output_frames();
                    }
                }

                #[cfg(feature = "drm")]
                let animation_active = self.state.compositor.cursor_animation_active()
                    || self.state.compositor.dock_animation_active()
                    || self.state.compositor.launcher_animation_active()
                    || self.state.compositor.dock_preview_animation_active()
                    || self.state.compositor.workspace_osd_active()
                    || self.state.compositor.notification_presentation_active()
                    || self.state.compositor.snap_assist_focus_animation_active()
                    || self.state.compositor.window_drag_animation_active()
                    || self.state.compositor.window_lifecycle_animation_active()
                    || self
                        .state
                        .compositor
                        .workspace_transition_progress()
                        .is_some()
                    || self.state.smithay_outputs.has_pending_cursor_work();

                #[cfg(not(feature = "drm"))]
                let animation_active = false;

                #[cfg(feature = "drm")]
                if animation_active {
                    self.state.compositor.request_all_output_frames();
                }

                #[cfg(feature = "drm")]
                let wallpaper_decode_pending = self.state.compositor.wallpaper_decode_pending();

                #[cfg(not(feature = "drm"))]
                let wallpaper_decode_pending = false;

                // Poll a pending wallpaper decode promptly without requesting
                // redundant frames while the current background is still valid.
                let mut dispatch_interval = if animation_active || wallpaper_decode_pending {
                    Duration::from_millis(16)
                } else {
                    Duration::from_millis(100)
                };
                // Animated UI assets wake the loop at their actual frame boundary.
                // The ordinary 100 ms idle cap still services pending decode results.
                if let Some(deadline) = self.state.compositor.next_animated_media_deadline() {
                    let until_frame = deadline
                        .saturating_duration_since(std::time::Instant::now())
                        .max(Duration::from_millis(1));
                    dispatch_interval = dispatch_interval.min(until_frame);
                }
                self.event_loop
                    .dispatch(dispatch_interval, &mut self.state)
                    .map_err(io::Error::other)?;

                // Apply user layout changes on the compositor thread. Never mutate
                // Smithay's keyboard state from the settings/UI worker thread.
                let mut keyboard_layout_source_disconnected = false;
                if let Some(receiver) = self.keyboard_layout_changes.take() {
                    loop {
                        match receiver.try_recv() {
                            Ok(change) => {
                                let apply_result = self.state.compositor
                                    .set_keyboard_layout(&change.selection.active)
                                    .map_err(|_| aurea_desktop_api::input::keyboard::KeyboardLayoutError::BackendFailure);
                                #[cfg(feature = "drm")]
                                if apply_result.is_ok() {
                                    self.refresh_native_keyboard_keymaps(&change.selection.active);
                                }
                                if let Some(manager) = self.keyboard_layout_manager.as_ref()
                                    && let Err(error) = manager
                                        .complete_layout_change(change.request_id, apply_result)
                                {
                                    eprintln!(
                                        "AureaOS: unable to report keyboard layout result: {error:?}"
                                    );
                                }
                                self.refresh_keyboard_layout_settings_snapshot();
                            }
                            Err(std::sync::mpsc::TryRecvError::Empty) => break,
                            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                                keyboard_layout_source_disconnected = true;
                                break;
                            }
                        }
                    }
                    if !keyboard_layout_source_disconnected {
                        self.keyboard_layout_changes = Some(receiver);
                    }
                }
                if keyboard_layout_source_disconnected {
                    self.keyboard_layout_changes = None;
                }

                // This deadline check runs independently of touch motion:
                // a stationary finger can therefore cross the long-press
                // threshold while the compositor is otherwise idle.
                self.state
                    .compositor
                    .poll_touchscreen_long_presses(std::time::Instant::now());

                #[cfg(feature = "drm")]
                self.state.compositor.poll_permission_consent_updates();
                self.state.compositor.poll_application_menu_updates();
                self.state
                    .compositor
                    .poll_keyboard_shortcut_settings_updates();

                super::text_insertion::process_requests(&mut self.state);
                #[cfg(feature = "drm")]
                self.state.compositor.poll_clipboard_selection_events();
                self.state.compositor.poll_animated_media();

                #[cfg(feature = "drm")]
                super::display_configuration::process_requests(&mut self.state);

                #[cfg(feature = "drm")]
                self.state.compositor.poll_workspace_osd();
                self.state.compositor.poll_workspace_transition();
                self.state.compositor.poll_snap_assist_focus_animation();
                #[cfg(feature = "drm")]
                self.state.compositor.poll_wallpaper_decode();

                #[cfg(feature = "drm")]
                self.state.compositor.apply_deferred_pointer_recenter();

                #[cfg(feature = "drm")]
                super::input::apply_pending_touchpad_settings(&mut self.state);
                #[cfg(feature = "drm")]
                super::input::apply_pending_touchpad_gesture_profiles(&mut self.state);
                #[cfg(feature = "drm")]
                super::input::apply_pending_pointer_settings(&mut self.state);
                #[cfg(feature = "drm")]
                super::input::apply_pending_pen_settings(&mut self.state);
                #[cfg(feature = "drm")]
                super::input::apply_pending_touchscreen_commands(&mut self.state);
                #[cfg(feature = "drm")]
                super::input::apply_pending_desktop_pointer_behavior(&mut self.state);

                #[cfg(feature = "drm")]
                super::rendering::render_pending_outputs(&mut self.state)?;

                if let Some(error) = self.state.error.take() {
                    return Err(error);
                }
            }

            Ok(())
        })();

        #[cfg(feature = "drm")]
        if let Some(transaction) = self.state.pending_display_configuration.take() {
            transaction.complete(Err(
                "display configuration was cancelled because the compositor is shutting down"
                    .to_owned(),
            ));
        }

        #[cfg(feature = "drm")]
        let cleanup_result = match self.state.smithay_outputs.disable_all() {
            Err(error) => Err(io::Error::other(format!(
                "Smithay KMS shutdown failed; presenter and GBM/GLES resources were retained: {error}"
            ))),
            Ok(()) => {
                // Release Smithay-owned swapchains only after every output has
                // stopped scanning out. Then disable untransferred native surfaces
                // before releasing the shared GBM and renderer dependencies.
                self.state.smithay_outputs.clear();
                match super::drm_surface_lifecycle::clear_all(&mut self.state) {
                    None => {
                        // Smithay presenters and untransferred native surfaces are
                        // disabled. Drop GLES/EGL contexts before their shared
                        // GBM devices so no renderer retains a stale device.
                        self.state.gles_backends.clear();
                        super::gbm_lifecycle::clear_gbm_devices(&mut self.state);
                        Ok(())
                    }
                    Some(error) => Err(io::Error::other(format!(
                        "{error}; dependent GBM resources were retained"
                    ))),
                }
            }
        };

        #[cfg(not(feature = "drm"))]
        let cleanup_result: io::Result<()> = Ok(());

        if run_result.is_ok() {
            eprintln!(
                "AureaOS compositor: event loop stopped cleanly; DRM/GBM/graphics cleanup completed={}",
                cleanup_result.is_ok()
            );
        } else if let Err(error) = &run_result {
            eprintln!("AureaOS compositor: event loop failed: {error}");
        }

        match (run_result, cleanup_result) {
            (Err(primary), Err(cleanup)) => {
                eprintln!("AureaOS: graphics cleanup also failed during shutdown: {cleanup}");
                Err(primary)
            }
            (Err(primary), Ok(())) => Err(primary),
            (Ok(()), Err(cleanup)) => Err(cleanup),
            (Ok(()), Ok(())) => Ok(()),
        }
    }
}
