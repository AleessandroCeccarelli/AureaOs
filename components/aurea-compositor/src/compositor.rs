// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Core Wayland compositor state and module coordination.

use std::{
    collections::{BTreeMap, HashMap, HashSet},
    sync::{Arc, Mutex},
    time::Instant,
};

use aurea_desktop_api::{
    desktop::DesktopManager as DesktopItemsManager, desktop::DockPresentationController,
    desktop_interaction::DesktopInteractionSender, input::InputDeviceProvider,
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
        cursor_animation::CursorLocateAnimation,
        cursor_trail::CursorTrail,
        interaction::{GestureProfile, InteractionEngine},
        pointer_settings::PointerSettings,
        pointer_shake::PointerShakeManager,
        pointing::{
            AbsolutePointerOutputMap, PointerManager, PointingDeviceService, TabletCalibrationMap,
            TabletOutputMap, TabletProfileStore, TabletToolRegistry, TouchscreenCalibration,
            TouchscreenCalibrationError, TouchscreenCalibrationMap, TouchscreenOutputMap,
            TouchscreenSlotMap, WindowManagementPreferencesStore,
        },
    },
    output::{OutputId, manager::OutputManager},
    window_manager::WindowManager,
};

mod desktop_click_tracker;
mod desktop_selection;
mod fractional_scale;
mod frame_scheduling;
mod keyboard;
mod keyboard_compose;
mod keyboard_num_lock_store;
mod keyboard_shortcuts;
mod output_configuration;
mod output_publication;
mod output_reconciliation;
mod pointer;
mod pointer_axis;
mod pointer_bounds;
mod pointer_button;
#[cfg(feature = "drm")]
mod pointer_gestures;
mod pointer_placement;
mod pointer_settings;
pub(crate) mod popup_placement;
mod rendering;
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
mod window_move_grab;
pub(crate) mod window_placement;
mod workspace;

use desktop_click_tracker::DesktopClickTracker;
use surface_output_tracking::SurfaceOutputTracker;

pub use frame_scheduling::CompositorFrameError;
pub use output_configuration::CompositorOutputConfigurationError;
pub use output_reconciliation::OutputReconciliationError;
pub use rendering::CompositorRenderError;

/// Core state owned by the AureaOS compositor.
pub struct AureaCompositor {
    dock_presentation: DockPresentationController,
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
    /// Durable default Num Lock preference, independent from the active XKB layout.
    keyboard_num_lock_store: keyboard_num_lock_store::KeyboardNumLockStore,
    /// XKB Compose state used only for Emoji Picker search text composition.
    emoji_compose: Option<keyboard_compose::XkbComposeState>,
    /// Super opens the Launcher only when released without forming a key chord.
    pending_launcher_key: Option<Keycode>,
    window_manager: WindowManager,
    /// Independent tiling preferences retained for each virtual workspace.
    tiling_configs: [crate::tiling::TilingConfig; WindowManager::WORKSPACE_COUNT],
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
    /// Lazily created animated-media decoder/cache; no worker exists until UI requests media.
    animated_media: Option<crate::render::text::AnimatedMediaRenderer>,
    desktop_items: [DesktopItemsManager; WindowManager::WORKSPACE_COUNT],
    desktop_selections: [Option<String>; WindowManager::WORKSPACE_COUNT],
    workspace_osd_until: Option<std::time::Instant>,
    workspace_transition: Option<(std::time::Instant, i8)>,
    output_manager: OutputManager,
    frame_scheduler: FrameScheduler,
    wayland_outputs: BTreeMap<OutputId, Output>,
    surface_output_tracker: SurfaceOutputTracker,
    cursor_image: CursorImageStatus,
    pointer_settings: PointerSettings,
    _pointer_gestures_state: smithay::wayland::pointer_gestures::PointerGesturesState,
    _tablet_manager_state: TabletManagerState,
    pointer_manager: PointerManager,
    touchscreen_outputs: TouchscreenOutputMap,
    absolute_pointer_outputs: AbsolutePointerOutputMap,
    tablet_outputs: TabletOutputMap,
    /// Physical tablet ownership and active-source arbitration for each pen/tool.
    tablet_tools: TabletToolRegistry,
    tablet_calibrations: TabletCalibrationMap,
    tablet_profiles: TabletProfileStore,
    touchscreen_calibrations: TouchscreenCalibrationMap,
    touchscreen_slots: TouchscreenSlotMap,
    interaction_engine: InteractionEngine,
    #[cfg(feature = "drm")]
    pointer_gesture_owner: pointer_gestures::PointerGestureOwner,
    desktop_interactions: DesktopInteractionSender,
    desktop_selection: aurea_desktop_api::desktop_interaction::DesktopSelectionController,
    desktop_click_tracker: DesktopClickTracker,
    /// Pointer buttons consumed by compositor-owned desktop panels.
    desktop_panel_consumed_buttons: HashSet<(aurea_desktop_api::input::InputDeviceId, u32)>,
    /// Independent shake-detection history for each physical pointer device.
    pointer_shake: PointerShakeManager,
    cursor_locate_animation: CursorLocateAnimation,
    cursor_trail: CursorTrail,
    /// Keeps frames flowing briefly while the first native cursor asset is decoded and uploaded.
    cursor_asset_warmup_until: Option<std::time::Instant>,
    /// Defers output-driven pointer recentering until any active client grab ends.
    pointer_recenter_pending: bool,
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

impl AureaCompositor {
    /// Creates the compositor protocol states and managers.
    pub fn new(
        display: &DisplayHandle,
        desktop_interactions: DesktopInteractionSender,
        dock_presentation: DockPresentationController,
        tiling_settings: aurea_desktop_api::tiling::TilingSettingsController,
        clipboard_provider: Option<Arc<dyn aurea_desktop_api::clipboard::ClipboardProvider>>,
    ) -> Self {
        let compositor_state = CompositorState::new::<Self>(display);
        // Advertise the mandatory Wayland SHM formats for native desktop and application surfaces.
        let shm_state = ShmState::new::<Self>(display, vec![Format::Argb8888, Format::Xrgb8888]);
        #[cfg(feature = "drm")]
        let dmabuf_state = DmabufState::new();
        let xdg_shell_state = XdgShellState::new::<Self>(display);
        let data_device_state = smithay::wayland::selection::data_device::DataDeviceState::new::<Self>(display);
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
            clipboard_clients: HashMap::new(),
            _text_input_manager_state: text_input_manager_state,
            _fractional_scale_manager_state: fractional_scale_manager_state,
            seat_state,
            seat,
            text_focus: text_focus::TextFocusTracker::default(),
            touch: None,
            consumed_shortcut_keys: HashSet::new(),
            keyboard_num_lock_store: keyboard_num_lock_store::KeyboardNumLockStore::default(),
            emoji_compose: keyboard_compose::XkbComposeState::new(),
            pending_launcher_key: None,
            window_manager: WindowManager::new(),
            tiling_configs: [crate::tiling::TilingConfig::default();
                WindowManager::WORKSPACE_COUNT],
            tiling_settings_revision: tiling_settings.revision(),
            window_management_revision: tiling_settings.window_management().revision(),
            tiling_settings_initialized: false,
            window_management_store,
            window_drag_preview: None,
            snap_assist: None,
            tiling_settings,
            popup_manager: smithay::desktop::PopupManager::default(),
            frame_callback_epoch: Instant::now(),
            pending_frame_callbacks: HashMap::new(),
            popup_placement_registry: popup_placement::PopupPlacementRegistry::default(),
            desktop_manager: DesktopManager::default(),
            wallpaper_runtime: std::sync::Mutex::new(WallpaperRuntime::new()),
            animated_media: None,
            desktop_items: std::array::from_fn(|_| DesktopItemsManager::default()),
            desktop_selections: std::array::from_fn(|_| None),
            workspace_osd_until: None,
            workspace_transition: None,
            output_manager: OutputManager::new(),
            frame_scheduler: FrameScheduler::new(),
            wayland_outputs: BTreeMap::new(),
            surface_output_tracker: SurfaceOutputTracker::new(),
            cursor_image: CursorImageStatus::default_named(),
            pointer_settings: PointerSettings::default(),
            _pointer_gestures_state: pointer_gestures_state,
            _tablet_manager_state: tablet_manager_state,
            pointer_manager: PointerManager::new(),
            touchscreen_outputs: TouchscreenOutputMap::new(),
            absolute_pointer_outputs: AbsolutePointerOutputMap::new(),
            tablet_outputs: TabletOutputMap::new(),
            tablet_tools: TabletToolRegistry::default(),
            tablet_calibrations: TabletCalibrationMap::default(),
            tablet_profiles: TabletProfileStore::default(),
            touchscreen_calibrations: TouchscreenCalibrationMap::default(),
            touchscreen_slots: TouchscreenSlotMap::new(),
            interaction_engine: InteractionEngine::new(),
            #[cfg(feature = "drm")]
            pointer_gesture_owner: pointer_gestures::PointerGestureOwner::default(),
            desktop_selection: desktop_interactions.selection_controller(),
            desktop_interactions,
            desktop_click_tracker: DesktopClickTracker::default(),
            desktop_panel_consumed_buttons: HashSet::new(),
            pointer_shake: PointerShakeManager::default(),
            cursor_locate_animation: CursorLocateAnimation::default(),
            cursor_trail: CursorTrail::default(),
            // The DRM builder starts this only after outputs are ready.
            cursor_asset_warmup_until: None,
            pointer_recenter_pending: false,
        };
        // Import persisted workspace layouts before the first event-loop sync.
        // The revision counters are initialized from the current controller,
        // so relying on change detection here would skip this initial snapshot.
        compositor.sync_tiling_settings();
        compositor
    }

    /// Authorizes the compositor-created Shell input-method connection.
    ///
    /// The caller must pass the ClientId returned by inserting the private
    /// socket-pair endpoint into this display. Never derive authorization from
    /// process credentials, UID, PID, or the public Wayland socket.
    pub(crate) fn authorize_trusted_input_method_client(&self, client_id: ClientId) {
        *self
            .trusted_input_method_client
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(client_id);
    }

    /// Returns the shared session clipboard provider, when supplied by the Shell.
    pub(crate) fn clipboard_provider(&self) -> Option<Arc<dyn aurea_desktop_api::clipboard::ClipboardProvider>> {
        self.clipboard_provider.as_ref().map(Arc::clone)
    }

    /// Maps a Wayland client identity to a provider-issued clipboard capability.
    pub(crate) fn clipboard_client_id(
        &mut self,
        client_id: ClientId,
    ) -> Option<aurea_desktop_api::clipboard::ClipboardClientId> {
        if let Some(id) = self.clipboard_clients.get(&client_id) {
            return Some(*id);
        }
        let provider = self.clipboard_provider.as_ref()?;
        let id = provider.register_client().ok()?;
        self.clipboard_clients.insert(client_id, id);
        Some(id)
    }

    /// Drops broker capabilities when their Wayland clients disconnect.
    pub(crate) fn prune_clipboard_clients(&mut self) {
        let disconnected = self
            .clipboard_clients
            .keys()
            .copied()
            .filter(|client| self.display_handle.get_client(*client).is_err())
            .collect::<Vec<_>>();
        if let Some(provider) = self.clipboard_provider.as_ref() {
            for client in disconnected {
                if let Some(id) = self.clipboard_clients.remove(&client) {
                    provider.unregister_client(id);
                }
            }
        }
    }

    /// Returns Smithay's Wayland data-device protocol state.
    pub(crate) fn wayland_data_device_state(&self) -> &smithay::wayland::selection::data_device::DataDeviceState {
        &self.data_device_state
    }

    /// Returns the Smithay shared-memory protocol state.
    pub(crate) fn wayland_shm_state(&self) -> &ShmState {
        &self.shm_state
    }

    /// Returns Smithay's linux-dmabuf protocol delegate state.
    #[cfg(feature = "drm")]
    pub(crate) fn wayland_dmabuf_state(&mut self) -> &mut DmabufState {
        &mut self.dmabuf_state
    }

    /// Updates per-surface DMA-BUF ownership without prematurely releasing a buffer
    /// that is still attached to another Wayland surface.
    #[cfg(feature = "drm")]
    pub(crate) fn update_dmabuf_buffer_lifecycle(&mut self, root: &WlSurface) {
        crate::render::surface_tree::update_surface_tree_dmabuf_buffer_lifecycle(
            root,
            &mut self.dmabuf_buffer_uses,
        );
    }

    /// Forgets registry ownership after the client destroys its wl_buffer resource.
    #[cfg(feature = "drm")]
    pub(crate) fn dmabuf_buffer_destroyed(
        &mut self,
        buffer: &smithay::reexports::wayland_server::protocol::wl_buffer::WlBuffer,
    ) {
        self.dmabuf_buffer_uses.buffer_destroyed(buffer);
    }

    /// Returns the last published feedback main-device identity, retained across VT pause.
    #[cfg(feature = "drm")]
    pub(crate) fn dmabuf_main_device(&self) -> Option<libc::dev_t> {
        self.dmabuf_main_device
    }

    /// Clears active DMA-BUF import targets while retaining the published protocol identity.
    #[cfg(feature = "drm")]
    pub(crate) fn clear_dmabuf_formats(&mut self) {
        self.dmabuf_formats = smithay::backend::allocator::format::FormatSet::default();
    }

    /// Checks the exact FourCC/modifier pair against active GLES import support.
    #[cfg(feature = "drm")]
    pub(crate) fn supports_dmabuf_format(
        &self,
        format: smithay::backend::allocator::Format,
    ) -> bool {
        self.dmabuf_formats.contains(&format)
    }

    /// Publishes linux-dmabuf feedback derived from active GLES renderers.
    #[cfg(feature = "drm")]
    pub(crate) fn initialize_dmabuf_global(
        &mut self,
        display: &DisplayHandle,
        formats: smithay::backend::allocator::format::FormatSet,
        feedback: DmabufFeedback,
        main_device: libc::dev_t,
    ) -> bool {
        self.dmabuf_formats = formats;
        self.dmabuf_main_device = Some(main_device);
        if let Some(global) = self.dmabuf_global.as_ref() {
            self.dmabuf_state.set_default_feedback(global, &feedback);
            return true;
        }
        self.dmabuf_global = Some(
            self.dmabuf_state
                .create_global_with_default_feedback::<Self>(display, &feedback),
        );
        true
    }

    /// Returns the Smithay compositor protocol state.
    pub fn compositor_state(&mut self) -> &mut CompositorState {
        &mut self.compositor_state
    }

    /// Returns the XDG shell protocol state.
    pub fn xdg_shell_state(&mut self) -> &mut XdgShellState {
        &mut self.xdg_shell_state
    }

    /// Returns the compositor-owned desktop manager.
    pub fn desktop_manager(&self) -> &DesktopManager {
        &self.desktop_manager
    }

    /// Returns mutable access to desktop appearance policy.
    pub fn desktop_manager_mut(&mut self) -> &mut DesktopManager {
        &mut self.desktop_manager
    }

    /// Returns the desktop-entry model for the active virtual workspace.
    pub fn desktop_items(&self) -> &DesktopItemsManager {
        &self.desktop_items[self.window_manager.active_workspace()]
    }

    /// Returns mutable access to the active workspace's desktop-entry model.
    pub fn desktop_items_mut(&mut self) -> &mut DesktopItemsManager {
        let workspace = self.window_manager.active_workspace();
        &mut self.desktop_items[workspace]
    }

    /// Applies a system Trash state consistently to every virtual workspace.
    pub fn set_trash_state_for_all_workspaces(
        &mut self,
        state: aurea_desktop_api::desktop::DesktopTrashState,
    ) {
        for desktop in &mut self.desktop_items {
            desktop.set_trash_state(state);
        }
    }

    /// Queues an animated UI asset without decoding on the compositor thread.
    ///
    /// The bounded media worker is created only for the first requested asset.
    pub fn request_animated_media(
        &mut self,
        key: impl Into<String>,
        format: aurea_media::AnimationFormat,
        encoded: Vec<u8>,
        limits: aurea_media::DecodeLimits,
    ) -> Result<(), String> {
        if self.animated_media.is_none() {
            self.animated_media = Some(
                crate::render::text::AnimatedMediaRenderer::new()
                    .map_err(|error| format!("Could not start animated-media worker: {error}"))?,
            );
        }
        let Some(renderer) = self.animated_media.as_mut() else {
            return Err("Animated-media renderer initialization did not complete".to_owned());
        };
        renderer.request(key, format, encoded, limits)
    }

    /// Draws a cached animated asset into a visible compositor-owned RGBA canvas.
    ///
    /// Call only while building a visible surface; this is also what registers
    /// its next frame deadline. Hidden surfaces must stop calling this method.
    pub fn draw_animated_media(
        &mut self,
        key: &str,
        pixels: &mut [u8],
        width: usize,
        height: usize,
        elapsed: std::time::Duration,
        left: i32,
        top: i32,
    ) -> Result<Option<std::time::Duration>, String> {
        let Some(renderer) = self.animated_media.as_mut() else {
            return Ok(None);
        };
        renderer.draw(key, pixels, width, height, elapsed, left, top)
    }

    /// Releases decoded frames and any pending redraw deadline for one asset.
    pub fn remove_animated_media(&mut self, key: &str) {
        if let Some(renderer) = self.animated_media.as_mut() {
            renderer.remove(key);
        }
    }

    /// Pauses frame scheduling for an asset while its owning surface is hidden.
    ///
    /// Decoded pixels remain cached; the next visible draw registers a new deadline.
    pub fn set_animated_media_visible(&mut self, key: &str, visible: bool) {
        if let Some(renderer) = self.animated_media.as_mut() {
            renderer.set_visible(key, visible);
        }
    }

    /// Collects completed decodes and schedules frames only for assets drawn visibly.
    pub fn poll_animated_media(&mut self) -> bool {
        let Some(renderer) = self.animated_media.as_mut() else {
            return false;
        };
        let previous_active = renderer.active_len();
        renderer.collect_ready();
        let decoded = renderer.active_len() != previous_active;
        let due = !renderer
            .take_due_redraws(std::time::Instant::now())
            .is_empty();
        if decoded || due {
            self.request_all_output_frames();
        }
        decoded || due
    }

    /// Earliest visible animated-media frame boundary for Calloop dispatch.
    pub fn next_animated_media_deadline(&self) -> Option<std::time::Instant> {
        self.animated_media
            .as_ref()
            .and_then(crate::render::text::AnimatedMediaRenderer::next_redraw_deadline)
    }

    /// Returns whether the workspace-number OSD is still visible.
    pub fn workspace_osd_active(&self) -> bool {
        self.workspace_osd_until
            .is_some_and(|deadline| std::time::Instant::now() < deadline)
    }

    /// Expires the workspace OSD after its short presentation interval.
    pub fn poll_workspace_osd(&mut self) -> bool {
        if self
            .workspace_osd_until
            .is_some_and(|deadline| std::time::Instant::now() >= deadline)
        {
            self.workspace_osd_until = None;
            self.request_all_output_frames();
            true
        } else {
            false
        }
    }

    /// Returns the eased progress and horizontal direction of the workspace transition.
    pub fn workspace_transition_progress(&self) -> Option<(f64, i8)> {
        const DURATION: std::time::Duration = std::time::Duration::from_millis(200);
        let (started, direction) = self.workspace_transition?;
        let elapsed = std::time::Instant::now().saturating_duration_since(started);
        let linear = (elapsed.as_secs_f64() / DURATION.as_secs_f64()).clamp(0.0, 1.0);
        let eased = linear * linear * (3.0 - 2.0 * linear);
        (linear < 1.0).then_some((eased, direction))
    }

    /// Ends the workspace transition once its short presentation interval elapses.
    pub fn poll_workspace_transition(&mut self) -> bool {
        const DURATION: std::time::Duration = std::time::Duration::from_millis(200);
        if self.workspace_transition.is_some_and(|(started, _)| {
            std::time::Instant::now().saturating_duration_since(started) >= DURATION
        }) {
            self.workspace_transition = None;
            self.request_all_output_frames();
            true
        } else {
            false
        }
    }

    /// Returns the window manager.
    pub fn window_manager(&mut self) -> &mut WindowManager {
        &mut self.window_manager
    }

    /// Returns mutable access to Smithay's nested popup registry.
    pub(crate) fn popup_manager(&mut self) -> &mut smithay::desktop::PopupManager {
        &mut self.popup_manager
    }

    /// Captures the callbacks present in the exact scene submitted to one output.
    ///
    /// Callback handles remain in the surface state until the matching KMS
    /// VBlank. A later client commit therefore cannot have its callbacks
    /// completed by an older frame. Destroyed surfaces are skipped during
    /// capture, while already captured callback resources are still completed
    /// if their surface is destroyed before the VBlank.
    pub(crate) fn capture_frame_callbacks(&mut self, output_id: OutputId) {
        let captured = self
            .surface_output_tracker
            .surfaces_for_output(output_id)
            .into_iter()
            .filter(|surface| surface.alive())
            .filter_map(|surface| {
                let callbacks = with_states(&surface, |states| {
                    let mut attributes = states.cached_state.get::<SurfaceAttributes>();
                    attributes
                        .current()
                        .frame_callbacks
                        .iter()
                        .cloned()
                        .collect::<Vec<_>>()
                });
                (!callbacks.is_empty()).then_some((surface, callbacks))
            })
            .collect();
        self.pending_frame_callbacks.insert(output_id, captured);
    }

    /// Completes only callbacks captured for the frame confirmed by this VBlank.
    pub(crate) fn complete_frame_callbacks(&mut self, output_id: OutputId) {
        let Some(captured) = self.pending_frame_callbacks.remove(&output_id) else {
            return;
        };
        let timestamp = self.frame_callback_epoch.elapsed().as_millis() as u32;

        for (surface, callbacks) in captured {
            if !surface.alive() {
                for callback in callbacks {
                    callback.done(timestamp);
                }
                continue;
            }

            let callback_ids = callbacks
                .iter()
                .map(|callback| callback.id())
                .collect::<HashSet<_>>();
            let completed = with_states(&surface, |states| {
                let mut attributes = states.cached_state.get::<SurfaceAttributes>();
                let pending = &mut attributes.current().frame_callbacks;
                let mut completed = Vec::new();
                pending.retain(|callback| {
                    if callback_ids.contains(&callback.id()) {
                        completed.push(callback.clone());
                        false
                    } else {
                        true
                    }
                });
                completed
            });
            for callback in completed {
                callback.done(timestamp);
            }
        }
    }

    /// Updates popup lifecycle bookkeeping after a surface commit.
    pub(crate) fn commit_popup_surface(&mut self, surface: &WlSurface) {
        self.popup_manager.commit(surface);
        self.popup_manager.cleanup();
    }

    /// Starts the protocol-mandated pointer and keyboard grabs for an XDG popup.
    pub(crate) fn start_popup_grab(
        &mut self,
        popup: smithay::desktop::PopupKind,
        seat_resource: &smithay::reexports::wayland_server::protocol::wl_seat::WlSeat,
        serial: smithay::utils::Serial,
    ) -> Result<(), smithay::desktop::PopupGrabError> {
        use smithay::desktop::{PopupKeyboardGrab, PopupPointerGrab, find_popup_root_surface};

        let Some(seat) = Seat::<Self>::from_resource(seat_resource) else {
            return Err(smithay::desktop::PopupGrabError::InvalidGrab);
        };
        let (Some(pointer), Some(keyboard)) = (seat.get_pointer(), seat.get_keyboard()) else {
            return Err(smithay::desktop::PopupGrabError::InvalidGrab);
        };

        let root = find_popup_root_surface(&popup)?;
        let grab = self
            .popup_manager
            .grab_popup::<Self>(root, popup, &seat, serial)?;

        // Both capabilities share the same PopupGrab serial. Smithay's default
        // handlers keep focus inside the popup tree, dismiss on outside clicks,
        // and restore the root surface when the grab ends.
        keyboard.set_grab(self, PopupKeyboardGrab::new(&grab), serial);
        pointer.set_grab(self, PopupPointerGrab::new(&grab), serial, Focus::Keep);
        Ok(())
    }

    /// Returns the cursor image currently requested by the focused Wayland client.
    pub fn cursor_image_status(&self) -> &CursorImageStatus {
        &self.cursor_image
    }

    /// Returns the current cursor locate animation scale for a frame timestamp.
    pub fn cursor_locate_scale(&self) -> f64 {
        self.cursor_locate_animation
            .scale_at(std::time::Instant::now())
    }

    /// Starts the first-use native cursor loading window after outputs are ready.
    ///
    /// This must run after DRM discovery: GPU/output initialization can take
    /// longer than the warm-up window started by the compositor constructor.
    /// Keeping frames scheduled here lets the asynchronous Xcursor worker and
    /// OpenGL ES upload finish even when the pointer is never moved after boot.
    pub(crate) fn begin_cursor_asset_warmup(&mut self) {
        self.cursor_asset_warmup_until =
            Some(std::time::Instant::now() + std::time::Duration::from_secs(3));
        self.request_all_output_frames();
    }

    /// Reports whether the locate effect still needs scheduled frames.
    pub fn cursor_animation_active(&self) -> bool {
        let now = std::time::Instant::now();
        let locate_active = self.cursor_locate_animation.is_active(now);
        let cursor_warmup = self
            .cursor_asset_warmup_until
            .is_some_and(|deadline| now < deadline);
        let named_cursor_animated = matches!(
            &self.cursor_image,
            CursorImageStatus::Named(icon)
                if matches!(
                    crate::input::cursor_theme::asset_name_for_icon(icon.name()),
                    "busy"
                )
        );
        let trail_active = self.cursor_trail.is_active(now);
        locate_active || trail_active || cursor_warmup || named_cursor_animated
    }

    /// Returns the seat-wide registry of connected pointing devices.
    pub fn pointing_devices(&self) -> &PointingDeviceService {
        self.pointer_manager.devices()
    }

    /// Registers a discovered pointing device and reconciles its per-device preferences.
    pub(crate) fn register_pointing_device(
        &mut self,
        descriptor: aurea_desktop_api::input::InputDeviceDescriptor,
    ) -> bool {
        let device_id = descriptor.id;
        let is_tablet = descriptor.kind == aurea_desktop_api::input::InputDeviceKind::Tablet;
        let persistent_id = descriptor.persistent_id.clone();

        // libinput can re-announce a sysname after capability changes or
        // physical replacement. A changed class or a conflicting stable
        // hardware identity is a lifecycle boundary: release held state and
        // discard the old device-scoped runtime preferences before reconnect.
        let identity_changed = self
            .pointer_manager
            .devices()
            .device(device_id)
            .is_some_and(|current| {
                current.kind != descriptor.kind
                    || matches!(
                        (&current.persistent_id, &descriptor.persistent_id),
                        (Some(previous), Some(next)) if previous != next
                    )
                    || matches!(
                        (current.vendor_id, descriptor.vendor_id),
                        (Some(previous), Some(next)) if previous != next
                    )
                    || matches!(
                        (current.product_id, descriptor.product_id),
                        (Some(previous), Some(next)) if previous != next
                    )
            });
        if identity_changed {
            tracing::info!(
                device_id = device_id.0,
                new_kind = ?descriptor.kind,
                "Pointing device identity or classification changed; resetting its runtime state"
            );
            self.disconnect_pointing_device(device_id);
        }

        if !self.pointer_manager.connect(descriptor) {
            return false;
        }
        if is_tablet {
            if let Some(identity) = persistent_id {
                if let Some(profile) = self.tablet_profiles.get(&identity) {
                    self.tablet_calibrations.set(device_id, profile);
                }
            }
        }
        true
    }

    /// Clears protocol state and unregisters a disconnected pointing device.
    pub(crate) fn disconnect_pointing_device(
        &mut self,
        device: aurea_desktop_api::input::InputDeviceId,
    ) -> bool {
        // A physical unplug can happen while a mouse button or touchpad
        // click is held. Deliver the seat-level release before the manager
        // drops the device's pressed-button bookkeeping.
        let time = smithay::utils::Clock::<smithay::utils::Monotonic>::new()
            .now()
            .as_millis() as u32;
        self.release_pointer_buttons_for_device(device, time);
        #[cfg(feature = "drm")]
        self.clear_pointing_device_state(device, time);
        #[cfg(not(feature = "drm"))]
        self.remove_pointing_device_state(device);
        self.pointer_manager.disconnect(device)
    }

    /// Assigns an absolute pointer-capable device to one enabled display.
    pub fn assign_absolute_pointer_output(
        &mut self,
        device: aurea_desktop_api::input::InputDeviceId,
        output: OutputId,
    ) -> bool {
        use aurea_desktop_api::input::{InputDeviceProvider, StandardInputCapability};
        if !self
            .pointer_manager
            .devices()
            .device(device)
            .is_some_and(|descriptor| {
                descriptor
                    .capabilities
                    .supports(StandardInputCapability::PointerMotion)
            })
            || !self
                .output_manager
                .registry()
                .get(output)
                .is_some_and(|display| display.is_enabled())
        {
            return false;
        }
        self.absolute_pointer_outputs.assign(device, output);
        true
    }

    /// Removes an explicit absolute-pointer mapping; single-output fallback applies.
    pub fn unassign_absolute_pointer_output(
        &mut self,
        device: aurea_desktop_api::input::InputDeviceId,
    ) -> bool {
        self.absolute_pointer_outputs.unassign(device)
    }

    /// Resolves the output without guessing on multi-monitor desktops.
    pub fn absolute_pointer_output(
        &self,
        device: aurea_desktop_api::input::InputDeviceId,
    ) -> Option<OutputId> {
        let enabled = self
            .output_manager
            .registry()
            .iter()
            .filter(|output| output.is_enabled())
            .map(|output| output.id());
        self.absolute_pointer_outputs.resolve(device, enabled)
    }

    /// Initializes the Wayland touch capability when a touchscreen is present.
    pub fn sync_touchscreen_capability(&mut self) {
        let connected = self
            .pointer_manager
            .devices()
            .has_kind(aurea_desktop_api::input::InputDeviceKind::Touchscreen);

        if connected && self.touch.is_none() {
            self.touch = Some(self.seat.add_touch());
        } else if !connected && self.touch.is_some() {
            self.seat.remove_touch();
            self.touch = None;
        }
    }

    /// Assigns a touchscreen to an enabled physical display.
    ///
    /// Returns false when the target output is missing or disabled.
    pub fn assign_touchscreen_output(
        &mut self,
        device: aurea_desktop_api::input::InputDeviceId,
        output: OutputId,
    ) -> bool {
        if !self
            .pointer_manager
            .devices()
            .device(device)
            .is_some_and(|descriptor| {
                descriptor.kind == aurea_desktop_api::input::InputDeviceKind::Touchscreen
            })
            || !self
                .output_manager
                .registry()
                .get(output)
                .is_some_and(|display| display.is_enabled())
        {
            return false;
        }

        self.touchscreen_outputs.assign(device, output);
        true
    }

    /// Sets an affine calibration profile for a connected touchscreen.
    ///
    /// Profiles are session-scoped and keyed by the compositor's device ID.
    pub fn set_touchscreen_calibration(
        &mut self,
        device: aurea_desktop_api::input::InputDeviceId,
        coefficients: [f64; 6],
    ) -> Result<(), TouchscreenCalibrationError> {
        if !self
            .pointer_manager
            .devices()
            .device(device)
            .is_some_and(|descriptor| {
                descriptor.kind == aurea_desktop_api::input::InputDeviceKind::Touchscreen
            })
        {
            return Err(TouchscreenCalibrationError::UnknownDevice);
        }

        let calibration = TouchscreenCalibration::new(coefficients)?;
        self.touchscreen_calibrations.set(device, calibration);
        Ok(())
    }

    /// Resets one touchscreen to the identity calibration.
    pub fn reset_touchscreen_calibration(
        &mut self,
        device: aurea_desktop_api::input::InputDeviceId,
    ) -> bool {
        self.touchscreen_calibrations.remove_device(device)
    }

    /// Removes an explicit touchscreen-to-display assignment.
    pub fn unassign_touchscreen_output(
        &mut self,
        device: aurea_desktop_api::input::InputDeviceId,
    ) -> bool {
        self.touchscreen_outputs.unassign(device)
    }

    /// Resolves a touchscreen against the currently enabled displays.
    ///
    /// Automatic routing is intentionally limited to single-monitor systems.
    pub fn touchscreen_output(
        &self,
        device: aurea_desktop_api::input::InputDeviceId,
    ) -> Option<OutputId> {
        let enabled = self
            .output_manager
            .registry()
            .iter()
            .filter(|output| output.is_enabled())
            .map(|output| output.id());

        self.touchscreen_outputs.resolve(device, enabled)
    }

    /// Returns the shared desktop interaction engine.
    pub fn interaction_engine(&self) -> &InteractionEngine {
        &self.interaction_engine
    }

    /// Replaces the default desktop gesture bindings.
    pub fn set_gesture_profile(&mut self, profile: GestureProfile) {
        self.interaction_engine.set_profile(profile);
    }

    /// Returns the output manager.
    pub fn output_manager(&mut self) -> &mut OutputManager {
        &mut self.output_manager
    }

    /// Updates a surface's Wayland output membership after its geometry changes.
    ///
    /// The caller supplies only enabled outputs whose logical bounds intersect
    /// the surface's committed geometry.
    pub fn update_surface_output_membership(
        &mut self,
        surface: &WlSurface,
        intersecting_outputs: impl IntoIterator<Item = (OutputId, Output)>,
    ) {
        self.surface_output_tracker
            .reconcile(surface, intersecting_outputs);
    }

    /// Sends leave events and forgets a surface that has been unmapped.
    pub fn forget_surface_output_membership(&mut self, surface: &WlSurface) {
        self.surface_output_tracker.remove_surface(surface);
    }

    /// Sends leave events for every surface in an unmapped surface tree.
    pub(crate) fn forget_surface_tree_output_membership(&mut self, root: &WlSurface) {
        for surface in crate::render::surface_tree::collect_surface_tree_surfaces(root) {
            self.surface_output_tracker.remove_surface(&surface);
        }
    }

    /// Sends leave events for an output that has been disabled or removed.
    pub fn forget_output_membership(&mut self, output_id: OutputId) {
        self.pending_frame_callbacks.remove(&output_id);
        self.surface_output_tracker.remove_output(output_id);
        self.touchscreen_outputs.remove_output(output_id);
        self.absolute_pointer_outputs.remove_output(output_id);
        self.tablet_outputs.remove_output(output_id);
    }

    /// Reconciles mapped surfaces against enabled outputs and updates client scale.
    pub(crate) fn reconcile_surface_outputs(&mut self) {
        surface_output_reconciliation::reconcile(self);
    }

    /// Clears gesture and touchscreen routing state for a disconnected device.
    pub fn remove_pointing_device_state(
        &mut self,
        device: aurea_desktop_api::input::InputDeviceId,
    ) {
        let time = smithay::utils::Clock::<smithay::utils::Monotonic>::new()
            .now()
            .as_millis() as u32;
        self.handle_touch_cancel(device, time);
        self.release_pointer_buttons_for_device(device, time);
        self.interaction_engine.remove_device(device);
        self.pointer_shake.remove(device);
        self.touchscreen_outputs.remove_device(device);
        self.absolute_pointer_outputs.remove_device(device);
        self.tablet_outputs.remove_device(device);
        self.tablet_calibrations.remove_device(device);
        self.touchscreen_calibrations.remove_device(device);
        self.touchscreen_slots.remove_device(device);
        self.pointer_manager.remove_device_state(device);
    }

    /// Releases tracker entries for destroyed Wayland surfaces.
    pub fn prune_surface_output_membership(&mut self) {
        self.surface_output_tracker.prune_dead_surfaces();
    }
}

#[cfg(test)]
#[path = "../tests/unit/shm_protocol.rs"]
mod shm_protocol_tests;
