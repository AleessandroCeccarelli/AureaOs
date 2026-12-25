// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Core Wayland compositor state and module coordination.

use std::{
    collections::{BTreeMap, HashMap, HashSet},
    sync::{Arc, Mutex, mpsc::Receiver},
    time::Instant,
};

use aurea_desktop_api::clipboard::ClipboardSelectionEvent;
use aurea_input::TouchContactManager;
use aurea_desktop_api::{
    desktop::{
        DesktopManager as DesktopItemsManager, DockPresentationController, DockWindowsController,
    },
    desktop_interaction::DesktopInteractionSender,
    input::InputDeviceProvider,
};

use smithay::{
    backend::input::Keycode,
    input::{
        Seat, SeatHandler, SeatState,
        pointer::{CursorImageStatus, Focus},
        touch::TouchHandle,
    },
    output::Output,
    reexports::wayland_server::{
        DisplayHandle, Resource,
        backend::ClientId,
        protocol::{wl_callback::WlCallback, wl_shm::Format, wl_surface::WlSurface},
    },
    utils::IsAlive,
    wayland::{
        compositor::{CompositorState, SurfaceAttributes, with_states},
        input_method::{InputMethodHandler, InputMethodManagerState, PopupSurface},
        shell::xdg::XdgShellState,
        shm::ShmState,
        tablet_manager::{TabletManagerState, TabletSeatHandler},
        text_input::TextInputManagerState,
    },
};

#[cfg(feature = "drm")]
use smithay::wayland::dmabuf::{DmabufFeedback, DmabufGlobal, DmabufState};

use crate::{
    desktop::{DesktopManager, WallpaperRuntime},
    frame::FrameScheduler,
    input::{
        coordinator::InteractionCoordinator,
        cursor_animation::CursorLocateAnimation,
        cursor_trail::CursorTrail,
        interaction::{GestureProfile, InteractionEngine},
        pointer_settings::PointerSettings,
        pointing::{
            AbsolutePointerOutputMap, PointerManager, PointingDeviceService, TabletCalibrationMap,
            TabletOutputMap, TabletProfileStore, TabletToolRegistry,
            TouchscreenCalibration, TouchscreenCalibrationError, TouchscreenCalibrationMap,
            TouchscreenCalibrationSessions, TouchscreenCalibrationStore, TouchscreenOutputMap,
            TouchscreenOutputStore, TouchscreenSlotMap, WindowManagementPreferencesStore,
        },
    },
    output::{OutputId, manager::OutputManager},
    window_manager::WindowManager,
};

#[cfg(feature = "drm")]
use crate::server::{
    NativeTabletEvent, NativeTabletPadLifecycleEvent, TabletPadPublication, TabletToolPublication,
    TabletWaylandManager,
};

mod clipboard_flyout_input;
mod clipboard_flyout_keys;
mod cursor;
mod desktop_activation;
mod desktop_click_tracker;
mod desktop_selection;
mod desktop_services;
mod dock;
mod fractional_scale;
mod frame_scheduling;
mod hardware_keys_input;
pub(crate) mod input_coordination;
mod interaction;
pub(crate) mod keyboard;
mod keyboard_compose;
mod keyboard_geometry_store;
mod keyboard_num_lock_store;
mod keyboard_shortcuts;
mod notification_center_input;
mod notification_toasts_input;
mod output_configuration;
mod output_membership;
mod output_publication;
mod output_reconciliation;
mod pointer;
mod pointer_axis;
mod pointer_bounds;
pub(crate) mod pointer_button;
#[cfg(feature = "drm")]
mod pointer_gestures;
mod pointer_placement;
mod pointer_location;
mod pointer_position;
mod pointer_settings;
mod pointing_devices;
pub(crate) mod popup_placement;
mod protocol_resources;
mod rendering;
mod settings_text_input;
mod snap_assist;
mod surface_output_reconciliation;
mod surface_output_tracking;
#[cfg(feature = "drm")]
mod tablet;
mod tablet_calibration;
mod tablet_output_mapping;
mod text_focus;
pub(crate) mod tiling;
mod touchscreen;
mod touchscreen_calibration;
mod touchscreen_management;
mod window_move_grab;
pub(crate) mod window_placement;
mod windows;
mod workspace;
mod workspace_transitions;

use desktop_click_tracker::DesktopClickTracker;
use surface_output_tracking::SurfaceOutputTracker;

pub use frame_scheduling::CompositorFrameError;
pub use output_configuration::CompositorOutputConfigurationError;
pub use output_reconciliation::OutputReconciliationError;
pub use rendering::CompositorRenderError;

/// Core state owned by the AureaOS compositor.
pub struct AureaCompositor {
    dock_presentation: DockPresentationController,
    dock_windows: DockWindowsController,
    dock_previews: aurea_desktop_api::desktop::DockPreviewController,
    dock_system_status: aurea_desktop_api::desktop::DockSystemStatusController,
    dock_favorites: aurea_desktop_api::desktop::DockFavoritesController,
    applications: aurea_desktop_api::desktop::DesktopApplicationsController,
    compositor_state: CompositorState,
    display_handle: DisplayHandle,
    shm_state: ShmState,
    #[cfg(feature = "drm")]
    dmabuf_state: DmabufState,
    #[cfg(feature = "drm")]
    dmabuf_global: Option<DmabufGlobal>,
    #[cfg(feature = "drm")]
    dmabuf_formats: smithay::backend::allocator::format::FormatSet,
    #[cfg(feature = "drm")]
    dmabuf_main_device: Option<libc::dev_t>,
    #[cfg(feature = "drm")]
    dmabuf_buffer_uses: crate::render::surface_tree::DmabufBufferUseRegistry,
    xdg_shell_state: XdgShellState,
    /// Input-method-v2 is visible only to the exact compositor-created Shell client.
    trusted_input_method_client: Arc<Mutex<Option<ClientId>>>,
    _input_method_manager_state: InputMethodManagerState,
    data_device_state: smithay::wayland::selection::data_device::DataDeviceState,
    clipboard_provider: Option<Arc<dyn aurea_desktop_api::clipboard::ClipboardProvider>>,
    clipboard_selection_events: Option<Receiver<ClipboardSelectionEvent>>,
    clipboard_clients: HashMap<ClientId, aurea_desktop_api::clipboard::ClipboardClientId>,
    _text_input_manager_state: TextInputManagerState,
    _fractional_scale_manager_state:
        smithay::wayland::fractional_scale::FractionalScaleManagerState,
    seat_state: SeatState<Self>,
    seat: Seat<Self>,
    /// Compositor-owned generations for the active text-input destination.
    text_focus: text_focus::TextFocusTracker,
    touch: Option<TouchHandle<Self>>,
    consumed_shortcut_keys: HashSet<Keycode>,
    /// User-editable global shortcut bindings, authoritative for desktop chord resolution.
    keyboard_shortcut_settings:
        aurea_desktop_api::input::keyboard::KeyboardShortcutSettingsController,
    /// Last shortcut-settings revision projected into output frames.
    keyboard_shortcut_settings_revision: u64,
    /// Shortcut currently awaiting a replacement key chord from Settings.
    keyboard_shortcut_capture: Option<aurea_desktop_api::input::keyboard::KeyboardShortcutId>,
    /// Durable default Num Lock preference, independent from the active XKB layout.
    keyboard_num_lock_store: keyboard_num_lock_store::KeyboardNumLockStore,
    /// Durable physical ANSI/ISO/JIS geometry preferences keyed by stable device identity.
    keyboard_geometry_store: keyboard_geometry_store::KeyboardGeometryStore,
    /// Stable privacy-preserving identities for currently connected keyboards.
    keyboard_device_identities: HashMap<aurea_desktop_api::input::InputDeviceId, String>,
    /// XKB Compose state used only for Emoji Picker search text composition.
    emoji_compose: Option<keyboard_compose::XkbComposeState>,
    /// Super opens the Launcher only when released without forming a key chord.
    pending_launcher_key: Option<Keycode>,
    window_manager: WindowManager,
    /// Independent tiling preferences retained for each virtual workspace.
    tiling_configs: Vec<crate::tiling::TilingConfig>,
    /// Shared Shell-owned tiling preferences sampled on the compositor thread.
    tiling_settings: aurea_desktop_api::tiling::TilingSettingsController,
    tiling_settings_revision: u64,
    window_management_revision: u64,
    /// Forces the first shared-settings snapshot to be imported even when
    /// the controller's initial revision counters already match.
    tiling_settings_initialized: bool,
    /// Durable user preferences for global Snap and per-workspace automatic Tiling.
    window_management_store: WindowManagementPreferencesStore,
    /// Immutable overlay geometry published by the active window-move grab.
    window_drag_preview: Option<crate::tiling::drag::DragPreview>,
    /// Keyboard-focused card in the standalone six-layout Snap picker.
    snap_layout_selected_index: usize,
    /// Explicit same-output window choices retained after a Snap Bar placement.
    snap_assist: Option<snap_assist::SnapAssistSession>,
    /// Tracks nested XDG popup trees and protocol popup grabs.
    popup_manager: smithay::desktop::PopupManager,
    /// Monotonic origin for 32-bit Wayland frame callback timestamps.
    frame_callback_epoch: Instant,
    /// Callbacks captured by each queued output frame, completed only at its VBlank.
    pending_frame_callbacks: HashMap<OutputId, Vec<(WlSurface, Vec<WlCallback>)>>,
    pub(crate) popup_placement_registry: popup_placement::PopupPlacementRegistry,
    desktop_manager: DesktopManager,
    /// Decodes selected wallpaper assets off the render thread and retains CPU pixels.
    wallpaper_runtime: std::sync::Mutex<WallpaperRuntime>,
    wallpaper_preferences_sink:
        Option<Arc<dyn aurea_desktop_api::desktop::WallpaperPreferencesSink>>,
    /// Lazily created animated-media decoder/cache; no worker exists until UI requests media.
    animated_media: Option<crate::render::text::AnimatedMediaRenderer>,
    /// Stable identity parallel to each per-workspace desktop-state slot.
    workspace_state_ids: Vec<u64>,
    desktop_items: Vec<DesktopItemsManager>,
    desktop_selections: Vec<Option<String>>,
    workspace_osd_until: Option<std::time::Instant>,
    workspace_transition: Option<(std::time::Instant, i8)>,
    output_manager: OutputManager,
    frame_scheduler: FrameScheduler,
    wayland_outputs: BTreeMap<OutputId, Output>,
    surface_output_tracker: SurfaceOutputTracker,
    cursor_image: CursorImageStatus,
    pointer_settings: PointerSettings,
    /// AureaOS-owned cursor position; the Wayland seat is a temporary protocol adapter.
    pointer_position: pointer_position::PointerPositionState,
    _pointer_gestures_state: smithay::wayland::pointer_gestures::PointerGesturesState,
    /// Lets clients ask for a cursor by name (`wp_cursor_shape_v1`); the
    /// request lands in `cursor_image` as `CursorImageStatus::Named`.
    _cursor_shape_state: smithay::wayland::cursor_shape::CursorShapeManagerState,
    /// Last toast/OSD revisions drawn, so new notifications wake the render loop.
    notification_seen: (u64, u64),
    notification_osd_was_active: bool,
    _tablet_manager_state: TabletManagerState,
    /// AureaOS-owned tablet-v2 publication bookkeeping; live Wayland resources
    /// remain on Smithay until the atomic protocol-dispatch cutover.
    #[cfg(feature = "drm")]
    tablet_wayland_manager: TabletWaylandManager<ClientId>,
    pointer_manager: PointerManager,
    touchscreen_outputs: TouchscreenOutputMap,
    /// Stable physical monitor keys used to restore touchscreen assignments.
    display_unit_keys: HashMap<OutputId, String>,
    touchscreen_output_store: TouchscreenOutputStore,
    absolute_pointer_outputs: AbsolutePointerOutputMap,
    tablet_outputs: TabletOutputMap,
    /// Physical tablet ownership and active-source arbitration for each pen/tool.
    tablet_tools: TabletToolRegistry,
    tablet_calibrations: TabletCalibrationMap,
    tablet_profiles: TabletProfileStore,
    touchscreen_calibrations: TouchscreenCalibrationMap,
    touchscreen_calibration_store: TouchscreenCalibrationStore,
    touchscreen_calibration_sessions: TouchscreenCalibrationSessions,
    touchscreen_slots: TouchscreenSlotMap,
    /// Per-contact tap/drag qualification for native touchscreen sequences.
    touch_contact_manager: TouchContactManager,
    /// Stable ownership for active physical input sequences.
    interaction_coordinator: InteractionCoordinator,
    interaction_engine: InteractionEngine,
    #[cfg(feature = "drm")]
    pointer_gesture_owner: pointer_gestures::PointerGestureOwner,
    desktop_interactions: DesktopInteractionSender,
    application_menus: aurea_desktop_api::desktop::ApplicationMenuBarController,
    application_menu_revision: u64,
    /// Keyboard navigation state for the focused application's shared menu bar.
    application_menu_state:
        aurea_human_interfaces::application_menu_interaction::ApplicationMenuBarState,
    permission_consent_revision: u64,
    desktop_selection: aurea_desktop_api::desktop_interaction::DesktopSelectionController,
    desktop_click_tracker: DesktopClickTracker,
    /// Pointer buttons consumed by compositor-owned desktop panels.
    desktop_panel_consumed_buttons: HashSet<(aurea_desktop_api::input::InputDeviceId, u32)>,
    /// Touchpad whose pointer-speed slider currently owns a primary-button drag.
    touchpad_speed_drag: Option<aurea_desktop_api::input::InputDeviceId>,
    /// Independent shake-detection history for each physical pointer device.
    pointer_shake: aurea_input::MouseShakeManager,
    cursor_locate_animation: CursorLocateAnimation,
    cursor_trail: CursorTrail,
    /// Keeps frames flowing briefly while the first native cursor asset is decoded and uploaded.
    cursor_asset_warmup_until: Option<std::time::Instant>,
    /// Defers output-driven pointer recentering until any active client grab ends.
    pointer_recenter_pending: bool,
    /// Current page of display choices shown on touchscreen Settings cards.
    touchscreen_output_page: usize,
    /// Active subpage in System Settings > Mouse and Touchpad.
    pointing_settings_tab: crate::render::PointingSettingsTab,
    /// Active subpage in System Settings > Keyboard.
    keyboard_settings_tab: crate::render::KeyboardSettingsTab,
    /// Immutable keyboard layout catalogue and application state shown in Settings.
    keyboard_layout_settings: aurea_desktop_api::input::keyboard::KeyboardLayoutSettingsSnapshot,
    keyboard_layout_manager:
        Option<Arc<dyn aurea_desktop_api::input::keyboard::KeyboardLayoutManager>>,
    /// Active guided keyboard-identification prompt, if one is awaiting user input.
    keyboard_identification:
        Option<aurea_desktop_api::input::keyboard::KeyboardIdentificationPresentation>,
}

impl TabletSeatHandler for AureaCompositor {}

impl InputMethodHandler for AureaCompositor {
    fn new_popup(&mut self, _surface: PopupSurface) {}
    fn dismiss_popup(&mut self, _surface: PopupSurface) {}
    fn popup_repositioned(&mut self, _surface: PopupSurface) {}
    fn parent_geometry(
        &self,
        _parent: &WlSurface,
    ) -> smithay::utils::Rectangle<i32, smithay::utils::Logical> {
        smithay::utils::Rectangle::default()
    }
}

impl SeatHandler for AureaCompositor {
    type KeyboardFocus = WlSurface;
    type PointerFocus = WlSurface;
    type TouchFocus = WlSurface;

    fn seat_state(&mut self) -> &mut SeatState<Self> {
        &mut self.seat_state
    }

    fn focus_changed(&mut self, seat: &Seat<Self>, focused: Option<&WlSurface>) {
        self.text_focus.keyboard_focus_changed();
        smithay::wayland::selection::data_device::set_data_device_focus(
            &self.display_handle,
            seat,
            focused.and_then(|surface| surface.client()),
        );
    }

    fn cursor_image(&mut self, _seat: &Seat<Self>, image: CursorImageStatus) {
        self.cursor_image = image;
        if matches!(&self.cursor_image, CursorImageStatus::Named(_)) {
            self.cursor_asset_warmup_until =
                Some(std::time::Instant::now() + std::time::Duration::from_secs(3));
        }
        self.request_all_output_frames();
    }
}

/// Closely related session services consumed during compositor construction.
/// Keeping them together prevents the constructor from accumulating one
/// argument for every platform capability.
pub(crate) struct CompositorSessionServices {
    pub desktop_interactions: DesktopInteractionSender,
    pub dock_presentation: DockPresentationController,
    pub dock_windows: DockWindowsController,
    pub dock_previews: aurea_desktop_api::desktop::DockPreviewController,
    pub dock_system_status: aurea_desktop_api::desktop::DockSystemStatusController,
    pub dock_favorites: aurea_desktop_api::desktop::DockFavoritesController,
    pub applications: aurea_desktop_api::desktop::DesktopApplicationsController,
    pub tiling_settings: aurea_desktop_api::tiling::TilingSettingsController,
    pub clipboard_provider: Option<Arc<dyn aurea_desktop_api::clipboard::ClipboardProvider>>,
    pub wallpaper_preferences_sink:
        Option<Arc<dyn aurea_desktop_api::desktop::WallpaperPreferencesSink>>,
}

impl AureaCompositor {
    /// Applies native tablet-pad lifecycle changes to the compositor-owned
    /// tablet-v2 publication registry.
    #[cfg(feature = "drm")]
    pub(crate) fn synchronize_tablet_pad_lifecycle(
        &mut self,
        events: impl IntoIterator<Item = NativeTabletPadLifecycleEvent>,
    ) -> Vec<TabletPadPublication<ClientId>> {
        let mut publications = Vec::new();
        for event in events {
            let next = match event {
                NativeTabletPadLifecycleEvent::Added { device, topology } => self
                    .tablet_wayland_manager
                    .register_pad_for_existing_clients(device, topology),
                NativeTabletPadLifecycleEvent::Removed(device) => self
                    .tablet_wayland_manager
                    .remove_pad_for_existing_clients(device),
            };
            publications.extend(next);
        }
        publications
    }

    /// Applies native pen lifecycle changes to the compositor-owned
    /// tablet-v2 publication registry.
    #[cfg(feature = "drm")]
    pub(crate) fn synchronize_tablet_tool_lifecycle(
        &mut self,
        events: impl IntoIterator<Item = NativeTabletEvent>,
    ) -> Vec<TabletToolPublication<ClientId>> {
        let mut publications = Vec::new();
        for event in events {
            let next = match event {
                NativeTabletEvent::ToolRegistered { id, metadata } => self
                    .tablet_wayland_manager
                    .register_tool_for_existing_clients(id, metadata),
                NativeTabletEvent::ToolRemoved { id } => self
                    .tablet_wayland_manager
                    .remove_tool_for_existing_clients(id),
                _ => continue,
            };
            publications.extend(next);
        }
        publications
    }

    /// Retires every tablet-v2 publication record belonging to a disconnected client.
    #[cfg(feature = "drm")]
    pub(crate) fn remove_tablet_client(&mut self, client: &ClientId) -> usize {
        self.tablet_wayland_manager.remove_client(client)
    }

    /// Publishes provider-owned application selections into Smithay's native
    /// data-device. Native Wayland selections remain owned by Smithay and are
    /// never mirrored back into the provider.
    pub(crate) fn poll_clipboard_selection_events(&mut self) {
        let Some(receiver) = self.clipboard_selection_events.take() else {
            return;
        };
        let mut changed = false;
        let mut disconnected = false;
        loop {
            match receiver.try_recv() {
                Ok(_) => changed = true,
                Err(std::sync::mpsc::TryRecvError::Empty) => break,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    disconnected = true;
                    break;
                }
            }
        }
        if !disconnected {
            self.clipboard_selection_events = Some(receiver);
        }
        if !changed {
            return;
        }
        let Some(provider) = self.clipboard_provider.as_ref() else {
            return;
        };
        let snapshot = provider.snapshot();
        // Native Wayland selections are never mirrored into ClipboardService.
        // Therefore both provider-owned offers (owner == None) and offers
        // published through the authenticated ApplicationClipboard facade
        // (owner == Some) must be exposed as compositor-owned data-device
        // selections. The owner ID remains provider-internal; Wayland reads
        // are authorized against the exact receiving client in send_selection.
        let Some(offer) = snapshot.offer else {
            // A provider clear may follow a failed observation of a newer
            // native Wayland selection. Never clear that native selection:
            // only Smithay selections carrying compositor user data belong
            // to ClipboardService and may be withdrawn here.
            if smithay::wayland::selection::data_device::current_data_device_selection_userdata::<
                Self,
            >(&self.seat)
            .is_some()
            {
                smithay::wayland::selection::data_device::clear_data_device_selection(
                    &self.display_handle,
                    &self.seat,
                );
            }
            return;
        };
        let mime_types = offer
            .mime_types()
            .iter()
            .map(|mime_type| mime_type.as_str().to_owned())
            .collect();
        smithay::wayland::selection::data_device::set_data_device_selection::<Self>(
            &self.display_handle,
            &self.seat,
            mime_types,
            offer.id(),
        );
    }

    /// Retains the shared manager so Settings can submit explicit layout choices.
    pub(crate) fn attach_keyboard_layout_manager(
        &mut self,
        manager: Arc<dyn aurea_desktop_api::input::keyboard::KeyboardLayoutManager>,
    ) {
        self.keyboard_layout_manager = Some(manager);
    }

    /// Requests a user-selected layout through the AureaOS-owned service.
    pub(crate) fn select_keyboard_layout_from_settings(
        &self,
        layout: aurea_desktop_api::input::keyboard::KeyboardLayoutId,
    ) -> bool {
        self.keyboard_layout_manager
            .as_ref()
            .is_some_and(|manager| manager.select_layout(layout).is_ok())
    }

    /// Publishes the authoritative keyboard layout state for System Settings.
    pub(crate) fn set_keyboard_layout_settings_snapshot(
        &mut self,
        snapshot: aurea_desktop_api::input::keyboard::KeyboardLayoutSettingsSnapshot,
    ) {
        let mut snapshot = snapshot;
        snapshot.page = self.keyboard_layout_settings.page;
        snapshot.search_query = self.keyboard_layout_settings.search_query.clone();
        snapshot.physical_geometry = self.keyboard_layout_settings.physical_geometry;
        snapshot.physical_keyboards = self.keyboard_layout_settings.physical_keyboards.clone();
        snapshot.selected_physical_keyboard =
            self.keyboard_layout_settings.selected_physical_keyboard;
        self.keyboard_layout_settings = snapshot;
        self.request_all_output_frames();
    }

    /// Registers a connected keyboard without assuming its physical geometry.
    pub(crate) fn register_physical_keyboard(
        &mut self,
        device: aurea_desktop_api::input::InputDeviceId,
        name: String,
        geometry: Option<aurea_desktop_api::input::keyboard::KeyboardGeometry>,
        identity: Option<String>,
    ) {
        if let Some(identity) = identity {
            self.keyboard_device_identities.insert(device, identity);
        }
        let keyboards = &mut self.keyboard_layout_settings.physical_keyboards;
        keyboards.retain(|keyboard| keyboard.device != device);
        keyboards.push(aurea_desktop_api::input::keyboard::PhysicalKeyboardInfo {
            device,
            name,
            geometry,
        });
        if self
            .keyboard_layout_settings
            .selected_physical_keyboard
            .is_none()
        {
            self.keyboard_layout_settings.selected_physical_keyboard = Some(device);
        }
        self.request_all_output_frames();
    }

    /// Selects one connected keyboard as the target of the physical preview.
    pub(crate) fn select_physical_keyboard(
        &mut self,
        device: aurea_desktop_api::input::InputDeviceId,
    ) {
        if self
            .keyboard_layout_settings
            .physical_keyboards
            .iter()
            .any(|keyboard| keyboard.device == device)
        {
            self.keyboard_layout_settings.selected_physical_keyboard = Some(device);
            self.request_all_output_frames();
        }
    }

    /// Updates one connected keyboard after identification or preference restore.
    pub(crate) fn update_physical_keyboard_geometry(
        &mut self,
        device: aurea_desktop_api::input::InputDeviceId,
        geometry: aurea_desktop_api::input::keyboard::KeyboardGeometry,
    ) {
        if geometry == aurea_desktop_api::input::keyboard::KeyboardGeometry::Unknown {
            return;
        }
        if let Some(keyboard) = self
            .keyboard_layout_settings
            .physical_keyboards
            .iter_mut()
            .find(|keyboard| keyboard.device == device)
        {
            keyboard.geometry = Some(geometry);
        }
        self.keyboard_layout_settings.physical_geometry = Some(geometry);
        self.request_all_output_frames();
    }

    /// Applies a manually selected physical geometry to one connected keyboard
    /// and persists it under that device's stable privacy-preserving identity.
    pub(crate) fn set_physical_keyboard_geometry(
        &mut self,
        device: aurea_desktop_api::input::InputDeviceId,
        geometry: aurea_desktop_api::input::keyboard::KeyboardGeometry,
    ) -> bool {
        if geometry == aurea_desktop_api::input::keyboard::KeyboardGeometry::Unknown {
            return false;
        }
        if !self
            .keyboard_layout_settings
            .physical_keyboards
            .iter()
            .any(|keyboard| keyboard.device == device)
        {
            return false;
        }
        if let Some(identity) = self.keyboard_device_identities.get(&device).cloned() {
            if let Err(error) = self.keyboard_geometry_store.set(identity, geometry) {
                tracing::warn!(device_id = device.0, %error, "Could not persist manually selected keyboard geometry");
                return false;
            }
        } else {
            // Some virtual or privacy-restricted devices expose no stable identity.
            // Honour the user's choice for this connection without inventing one.
            tracing::debug!(
                device_id = device.0,
                "Manual keyboard geometry applies to this session only; no stable identity is available"
            );
        }
        self.update_physical_keyboard_geometry(device, geometry);
        true
    }

    /// Removes a disconnected keyboard from the live Settings inventory.
    pub(crate) fn unregister_physical_keyboard(
        &mut self,
        device: aurea_desktop_api::input::InputDeviceId,
    ) {
        self.keyboard_layout_settings
            .physical_keyboards
            .retain(|keyboard| keyboard.device != device);
        self.keyboard_device_identities.remove(&device);
        if self.keyboard_layout_settings.selected_physical_keyboard == Some(device) {
            self.keyboard_layout_settings.selected_physical_keyboard = self
                .keyboard_layout_settings
                .physical_keyboards
                .first()
                .map(|keyboard| keyboard.device);
        }
        self.request_all_output_frames();
    }

    /// Returns the physical keyboard currently addressed by the visible identification prompt.
    pub(crate) fn keyboard_identification_device(
        &self,
    ) -> Option<aurea_desktop_api::input::InputDeviceId> {
        self.keyboard_identification
            .as_ref()
            .map(|presentation| presentation.prompt.device)
    }

    /// Publishes or dismisses the active keyboard-identification prompt.
    pub(crate) fn set_keyboard_identification_presentation(
        &mut self,
        presentation: Option<
            aurea_desktop_api::input::keyboard::KeyboardIdentificationPresentation,
        >,
    ) {
        if self.keyboard_identification != presentation {
            self.keyboard_identification = presentation;
            self.request_all_output_frames();
        }
    }

    /// Dismisses the identification prompt only when it belongs to the
    /// disconnected physical keyboard. Other connected keyboards may own it.
    pub(crate) fn dismiss_keyboard_identification_for(
        &mut self,
        device: aurea_desktop_api::input::InputDeviceId,
    ) -> bool {
        if self
            .keyboard_identification
            .as_ref()
            .is_some_and(|presentation| presentation.prompt.device == device)
        {
            self.dismiss_keyboard_identification()
        } else {
            false
        }
    }

    /// Opens the keyboard section after guided identification requires
    /// an explicit geometry or layout choice.
    pub(crate) fn open_keyboard_settings(&self) -> bool {
        self.desktop_interactions
            .send(
                aurea_desktop_api::desktop_interaction::DesktopInteraction::OpenSettingsSection {
                    section: aurea_desktop_api::desktop_interaction::SettingsSection::Keyboard,
                },
            )
            .is_ok()
    }

    /// Dismisses the active keyboard-identification prompt without changing
    /// the current software layout or guessing the keyboard's locale.
    pub(crate) fn dismiss_keyboard_identification(&mut self) -> bool {
        if self.keyboard_identification.take().is_some() {
            self.request_all_output_frames();
            true
        } else {
            false
        }
    }

    /// Restores a previously confirmed physical geometry for a stable device identity.
    pub(crate) fn saved_keyboard_geometry(
        &self,
        identity: &str,
    ) -> Option<aurea_desktop_api::input::keyboard::KeyboardGeometry> {
        self.keyboard_geometry_store.get(identity)
    }

    /// Persists a confirmed physical keyboard geometry without storing event codes or serials.
    pub(crate) fn save_keyboard_geometry(
        &mut self,
        identity: String,
        geometry: aurea_desktop_api::input::keyboard::KeyboardGeometry,
    ) -> std::io::Result<()> {
        self.keyboard_geometry_store.set(identity, geometry)
    }

    /// Returns the immutable keyboard layout state captured for Settings.
    pub(crate) fn keyboard_layout_settings_snapshot(
        &self,
    ) -> &aurea_desktop_api::input::keyboard::KeyboardLayoutSettingsSnapshot {
        &self.keyboard_layout_settings
    }

    pub(crate) fn new(display: &DisplayHandle, services: CompositorSessionServices) -> Self {
        let CompositorSessionServices {
            desktop_interactions,
            dock_presentation,
            dock_windows,
            dock_previews,
            dock_system_status,
            dock_favorites,
            applications,
            tiling_settings,
            clipboard_provider,
            wallpaper_preferences_sink,
        } = services;
        let clipboard_selection_events = clipboard_provider
            .as_ref()
            .map(|provider| provider.subscribe_selection_events());
        let permission_consent_revision = desktop_interactions
            .permission_consent_controller()
            .revision();
        let application_menus = desktop_interactions.application_menu_controller();
        let application_menu_revision = application_menus.snapshot().revision;
        let compositor_state = CompositorState::new::<Self>(display);
        // Advertise the mandatory Wayland SHM formats for native desktop and application surfaces.
        let shm_state = ShmState::new::<Self>(display, vec![Format::Argb8888, Format::Xrgb8888]);
        #[cfg(feature = "drm")]
        let dmabuf_state = DmabufState::new();
        let xdg_shell_state = XdgShellState::new::<Self>(display);
        let data_device_state =
            smithay::wayland::selection::data_device::DataDeviceState::new::<Self>(display);
        let trusted_input_method_client = Arc::new(Mutex::new(None::<ClientId>));
        let trusted_client_filter = Arc::clone(&trusted_input_method_client);
        // Only the Shell client registered through the private socket-pair may
        // see input-method-v2; public Wayland clients never receive this global.
        let input_method_manager_state =
            InputMethodManagerState::new::<Self, _>(display, move |client| {
                trusted_client_filter
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .as_ref()
                    .is_some_and(|trusted_id| client.id() == *trusted_id)
            });
        let text_input_manager_state = TextInputManagerState::new::<Self>(display);
        let fractional_scale_manager_state = fractional_scale::create_manager(display);
        let pointer_gestures_state =
            smithay::wayland::pointer_gestures::PointerGesturesState::new::<Self>(display);
        let tablet_manager_state = TabletManagerState::new::<Self>(display);
        let cursor_shape_state =
            smithay::wayland::cursor_shape::CursorShapeManagerState::new::<Self>(display);
        let window_management_store = WindowManagementPreferencesStore::default();
        let stored_window_preferences = window_management_store.preferences();
        let shared_window_preferences = tiling_settings.window_management();
        shared_window_preferences.set_snap_enabled(stored_window_preferences.snap_enabled);
        for (workspace, enabled) in stored_window_preferences
            .automatic_tiling_enabled
            .into_iter()
            .enumerate()
        {
            let _ = shared_window_preferences.set_automatic_tiling_enabled(workspace, enabled);
        }
        let mut seat_state = SeatState::new();
        let seat = seat_state.new_wl_seat(display, "seat0");

        let mut compositor = Self {
            dock_presentation,
            dock_windows,
            dock_previews,
            dock_system_status,
            dock_favorites,
            applications,
            compositor_state,
            display_handle: display.clone(),
            shm_state,
            #[cfg(feature = "drm")]
            dmabuf_state,
            #[cfg(feature = "drm")]
            dmabuf_global: None,
            #[cfg(feature = "drm")]
            dmabuf_formats: smithay::backend::allocator::format::FormatSet::default(),
            #[cfg(feature = "drm")]
            dmabuf_main_device: None,
            #[cfg(feature = "drm")]
            dmabuf_buffer_uses: crate::render::surface_tree::DmabufBufferUseRegistry::default(),
            xdg_shell_state,
            trusted_input_method_client,
            _input_method_manager_state: input_method_manager_state,
            data_device_state,
            clipboard_provider,
            clipboard_selection_events,
            clipboard_clients: HashMap::new(),
            _text_input_manager_state: text_input_manager_state,
            _fractional_scale_manager_state: fractional_scale_manager_state,
            seat_state,
            seat,
            text_focus: text_focus::TextFocusTracker::default(),
            touch: None,
            consumed_shortcut_keys: HashSet::new(),
            keyboard_shortcut_settings: desktop_interactions.keyboard_shortcut_settings_controller(),
            keyboard_shortcut_settings_revision: 0,
            keyboard_shortcut_capture: None,
            keyboard_num_lock_store: keyboard_num_lock_store::KeyboardNumLockStore::default(),
            keyboard_geometry_store: keyboard_geometry_store::KeyboardGeometryStore::default(),
            keyboard_device_identities: HashMap::new(),
            emoji_compose: keyboard_compose::XkbComposeState::new(),
            pending_launcher_key: None,
            window_manager: WindowManager::new(),
            tiling_configs: vec![crate::tiling::TilingConfig::default();
                WindowManager::WORKSPACE_COUNT],
            tiling_settings_revision: tiling_settings.revision(),
            window_management_revision: tiling_settings.window_management().revision(),
            tiling_settings_initialized: false,
            window_management_store,
            window_drag_preview: None,
            snap_layout_selected_index: 0,
            snap_assist: None,
            tiling_settings,
            popup_manager: smithay::desktop::PopupManager::default(),
            frame_callback_epoch: Instant::now(),
            pending_frame_callbacks: HashMap::new(),
            popup_placement_registry: popup_placement::PopupPlacementRegistry::default(),
            desktop_manager: DesktopManager::default(),
            wallpaper_runtime: std::sync::Mutex::new(WallpaperRuntime::new()),
            wallpaper_preferences_sink,
            animated_media: None,
            workspace_state_ids: (1..=WindowManager::WORKSPACE_COUNT as u64).collect(),
            desktop_items: (0..WindowManager::WORKSPACE_COUNT)
                .map(|_| DesktopItemsManager::default())
                .collect(),
            desktop_selections: vec![None; WindowManager::WORKSPACE_COUNT],
            workspace_osd_until: None,
            workspace_transition: None,
            output_manager: OutputManager::new(),
            frame_scheduler: FrameScheduler::new(),
            wayland_outputs: BTreeMap::new(),
            surface_output_tracker: SurfaceOutputTracker::new(),
            cursor_image: CursorImageStatus::default_named(),
            pointer_settings: PointerSettings::default(),
            pointer_position: pointer_position::PointerPositionState::default(),
            _pointer_gestures_state: pointer_gestures_state,
            _cursor_shape_state: cursor_shape_state,
            notification_seen: (0, 0),
            notification_osd_was_active: false,
            _tablet_manager_state: tablet_manager_state,
            #[cfg(feature = "drm")]
            tablet_wayland_manager: TabletWaylandManager::default(),
            pointer_manager: PointerManager::new(),
            touchscreen_outputs: TouchscreenOutputMap::new(),
            display_unit_keys: HashMap::new(),
            touchscreen_output_store: TouchscreenOutputStore::default(),
            absolute_pointer_outputs: AbsolutePointerOutputMap::new(),
            tablet_outputs: TabletOutputMap::new(),
            tablet_tools: TabletToolRegistry::default(),
            tablet_calibrations: TabletCalibrationMap::default(),
            tablet_profiles: TabletProfileStore::default(),
            touchscreen_calibrations: TouchscreenCalibrationMap::default(),
            touchscreen_calibration_store: TouchscreenCalibrationStore::default(),
            touchscreen_calibration_sessions: TouchscreenCalibrationSessions::default(),
            touchscreen_slots: TouchscreenSlotMap::new(),
            touch_contact_manager: TouchContactManager::new(),
            interaction_coordinator: InteractionCoordinator::new(),
            interaction_engine: InteractionEngine::new(),
            #[cfg(feature = "drm")]
            pointer_gesture_owner: pointer_gestures::PointerGestureOwner::default(),
            desktop_selection: desktop_interactions.selection_controller(),
            desktop_interactions,
            application_menus,
            application_menu_revision,
            application_menu_state: aurea_human_interfaces::application_menu_interaction::ApplicationMenuBarState::default(),
            permission_consent_revision,
            desktop_click_tracker: DesktopClickTracker::default(),
            desktop_panel_consumed_buttons: HashSet::new(),
            touchpad_speed_drag: None,
            pointer_shake: aurea_input::MouseShakeManager::default(),
            cursor_locate_animation: CursorLocateAnimation::default(),
            cursor_trail: CursorTrail::default(),
            // The DRM builder starts this only after outputs are ready.
            cursor_asset_warmup_until: None,
            pointer_recenter_pending: false,
            touchscreen_output_page: 0,
            pointing_settings_tab: crate::render::PointingSettingsTab::default(),
            keyboard_settings_tab: crate::render::KeyboardSettingsTab::default(),
            keyboard_layout_settings: Default::default(),
            keyboard_layout_manager: None,
            keyboard_identification: None,
        };
        // Import persisted workspace layouts before the first event-loop sync.
        // The revision counters are initialized from the current controller,
        // so relying on change detection here would skip this initial snapshot.
        compositor.sync_tiling_settings();
        compositor
    }
}

#[cfg(test)]
#[path = "../tests/unit/shm_protocol.rs"]
mod shm_protocol_tests;
