// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Runtime state owned by the compositor coordinator.
//!
//! Fields are visible to the compositor module and its focused child modules;
//! external components interact through compositor services, not field access.

use super::*;

/// Core state owned by the AureaOS compositor.
pub(super) struct AureaCompositor {
    pub(super) dock_presentation: DockPresentationController,
    pub(super) dock_windows: DockWindowsController,
    pub(super) dock_previews: aurea_desktop_api::desktop::DockPreviewController,
    pub(super) dock_system_status: aurea_desktop_api::desktop::DockSystemStatusController,
    pub(super) dock_favorites: aurea_desktop_api::desktop::DockFavoritesController,
    pub(super) applications: aurea_desktop_api::desktop::DesktopApplicationsController,
    pub(super) compositor_state: CompositorState,
    pub(super) display_handle: DisplayHandle,
    pub(super) shm_state: ShmState,
    #[cfg(feature = "drm")]
    pub(super) dmabuf_state: DmabufState,
    #[cfg(feature = "drm")]
    pub(super) dmabuf_global: Option<DmabufGlobal>,
    #[cfg(feature = "drm")]
    pub(super) dmabuf_formats: smithay::backend::allocator::format::FormatSet,
    #[cfg(feature = "drm")]
    pub(super) dmabuf_main_device: Option<libc::dev_t>,
    #[cfg(feature = "drm")]
    pub(super) dmabuf_buffer_uses: crate::render::surface_tree::DmabufBufferUseRegistry,
    pub(super) xdg_shell_state: XdgShellState,
    /// Input-method-v2 is visible only to the exact compositor-created Shell client.
    pub(super) trusted_input_method_client: Arc<Mutex<Option<ClientId>>>,
    pub(super) _input_method_manager_state: InputMethodManagerState,
    pub(super) data_device_state: smithay::wayland::selection::data_device::DataDeviceState,
    pub(super) clipboard_provider: Option<Arc<dyn aurea_desktop_api::clipboard::ClipboardProvider>>,
    pub(super) clipboard_selection_events: Option<Receiver<ClipboardSelectionEvent>>,
    pub(super) clipboard_clients: HashMap<ClientId, aurea_desktop_api::clipboard::ClipboardClientId>,
    pub(super) _text_input_manager_state: TextInputManagerState,
    pub(super) _fractional_scale_manager_state:
        smithay::wayland::fractional_scale::FractionalScaleManagerState,
    pub(super) seat_state: SeatState<Self>,
    pub(super) seat: Seat<Self>,
    /// Compositor-owned generations for the active text-input destination.
    pub(super) text_focus: text_focus::TextFocusTracker,
    pub(super) touch: Option<TouchHandle<Self>>,
    pub(super) consumed_shortcut_keys: HashSet<Keycode>,
    /// User-editable global shortcut bindings, authoritative for desktop chord resolution.
    pub(super) keyboard_shortcut_settings:
        aurea_desktop_api::input::keyboard::KeyboardShortcutSettingsController,
    /// Last shortcut-settings revision projected into output frames.
    pub(super) keyboard_shortcut_settings_revision: u64,
    /// Shortcut currently awaiting a replacement key chord from Settings.
    pub(super) keyboard_shortcut_capture: Option<aurea_desktop_api::input::keyboard::KeyboardShortcutId>,
    /// Durable default Num Lock preference, independent from the active XKB layout.
    pub(super) keyboard_num_lock_store: keyboard_num_lock_store::KeyboardNumLockStore,
    /// Durable physical ANSI/ISO/JIS geometry preferences keyed by stable device identity.
    pub(super) keyboard_geometry_store: keyboard_geometry_store::KeyboardGeometryStore,
    /// Stable privacy-preserving identities for currently connected keyboards.
    pub(super) keyboard_device_identities: HashMap<aurea_desktop_api::input::InputDeviceId, String>,
    /// XKB Compose state used only for Emoji Picker search text composition.
    pub(super) emoji_compose: Option<keyboard_compose::XkbComposeState>,
    /// Super opens the Launcher only when released without forming a key chord.
    pub(super) pending_launcher_key: Option<Keycode>,
    pub(super) window_manager: WindowManager,
    /// Independent tiling preferences retained for each virtual workspace.
    pub(super) tiling_configs: Vec<crate::tiling::TilingConfig>,
    /// Shared Shell-owned tiling preferences sampled on the compositor thread.
    pub(super) tiling_settings: aurea_desktop_api::tiling::TilingSettingsController,
    pub(super) tiling_settings_revision: u64,
    pub(super) window_management_revision: u64,
    /// Forces the first shared-settings snapshot to be imported even when
    /// the controller's initial revision counters already match.
    pub(super) tiling_settings_initialized: bool,
    /// Durable user preferences for global Snap and per-workspace automatic Tiling.
    pub(super) window_management_store: WindowManagementPreferencesStore,
    /// Immutable overlay geometry published by the active window-move grab.
    pub(super) window_drag_preview: Option<crate::tiling::drag::DragPreview>,
    /// Keyboard-focused card in the standalone six-layout Snap picker.
    pub(super) snap_layout_selected_index: usize,
    /// Explicit same-output window choices retained after a Snap Bar placement.
    pub(super) snap_assist: Option<snap_assist::SnapAssistSession>,
    /// Tracks nested XDG popup trees and protocol popup grabs.
    pub(super) popup_manager: smithay::desktop::PopupManager,
    /// Monotonic origin for 32-bit Wayland frame callback timestamps.
    pub(super) frame_callback_epoch: Instant,
    /// Callbacks captured by each queued output frame, completed only at its VBlank.
    pub(super) pending_frame_callbacks: HashMap<OutputId, Vec<(WlSurface, Vec<WlCallback>)>>,
    pub(crate) popup_placement_registry: popup_placement::PopupPlacementRegistry,
    pub(super) desktop_manager: DesktopManager,
    /// Decodes selected wallpaper assets off the render thread and retains CPU pixels.
    pub(super) wallpaper_runtime: std::sync::Mutex<WallpaperRuntime>,
    pub(super) wallpaper_preferences_sink:
        Option<Arc<dyn aurea_desktop_api::desktop::WallpaperPreferencesSink>>,
    /// Lazily created animated-media decoder/cache; no worker exists until UI requests media.
    pub(super) animated_media: Option<crate::render::text::AnimatedMediaRenderer>,
    /// Stable identity parallel to each per-workspace desktop-state slot.
    pub(super) workspace_state_ids: Vec<u64>,
    pub(super) desktop_items: Vec<DesktopItemsManager>,
    pub(super) desktop_selections: Vec<Option<String>>,
    pub(super) workspace_osd_until: Option<std::time::Instant>,
    pub(super) workspace_transition: Option<(std::time::Instant, i8)>,
    pub(super) output_manager: OutputManager,
    pub(super) frame_scheduler: FrameScheduler,
    pub(super) wayland_outputs: BTreeMap<OutputId, Output>,
    pub(super) surface_output_tracker: SurfaceOutputTracker,
    pub(super) cursor_image: CursorImageStatus,
    pub(super) pointer_settings: PointerSettings,
    /// AureaOS-owned cursor position; the Wayland seat is a temporary protocol adapter.
    pub(super) pointer_position: pointer_position::PointerPositionState,
    pub(super) _pointer_gestures_state: smithay::wayland::pointer_gestures::PointerGesturesState,
    /// Lets clients ask for a cursor by name (`wp_cursor_shape_v1`); the
    /// request lands in `cursor_image` as `CursorImageStatus::Named`.
    pub(super) _cursor_shape_state: smithay::wayland::cursor_shape::CursorShapeManagerState,
    /// Last toast/OSD revisions drawn, so new notifications wake the render loop.
    pub(super) notification_seen: (u64, u64),
    pub(super) notification_osd_was_active: bool,
    pub(super) _tablet_manager_state: TabletManagerState,
    /// AureaOS-owned tablet-v2 publication bookkeeping; live Wayland resources
    /// remain on Smithay until the atomic protocol-dispatch cutover.
    #[cfg(feature = "drm")]
    pub(super) tablet_wayland_manager: TabletWaylandManager<ClientId>,
    pub(super) pointer_manager: PointerManager,
    pub(super) touchscreen_outputs: TouchscreenOutputMap,
    /// Stable physical monitor keys used to restore touchscreen assignments.
    pub(super) display_unit_keys: HashMap<OutputId, String>,
    pub(super) touchscreen_output_store: TouchscreenOutputStore,
    pub(super) absolute_pointer_outputs: AbsolutePointerOutputMap,
    pub(super) tablet_outputs: TabletOutputMap,
    /// Physical tablet ownership and active-source arbitration for each pen/tool.
    pub(super) tablet_tools: TabletToolRegistry,
    pub(super) tablet_calibrations: TabletCalibrationMap,
    pub(super) tablet_profiles: TabletProfileStore,
    pub(super) touchscreen_calibrations: TouchscreenCalibrationMap,
    pub(super) touchscreen_calibration_store: TouchscreenCalibrationStore,
    pub(super) touchscreen_calibration_sessions: TouchscreenCalibrationSessions,
    pub(super) touchscreen_slots: TouchscreenSlotMap,
    /// Per-contact tap/drag qualification for native touchscreen sequences.
    pub(super) touch_contact_manager: TouchContactManager,
    /// Stable ownership for active physical input sequences.
    pub(super) interaction_coordinator: InteractionCoordinator,
    pub(super) interaction_engine: InteractionEngine,
    #[cfg(feature = "drm")]
    pub(super) pointer_gesture_owner: pointer_gestures::PointerGestureOwner,
    pub(super) desktop_interactions: DesktopInteractionSender,
    pub(super) application_menus: aurea_desktop_api::desktop::ApplicationMenuBarController,
    pub(super) application_menu_revision: u64,
    /// Keyboard navigation state for the focused application's shared menu bar.
    pub(super) application_menu_state:
        aurea_human_interfaces::application_menu_interaction::ApplicationMenuBarState,
    pub(super) permission_consent_revision: u64,
    pub(super) desktop_selection: aurea_desktop_api::desktop_interaction::DesktopSelectionController,
    pub(super) desktop_click_tracker: DesktopClickTracker,
    /// Pointer buttons consumed by compositor-owned desktop panels.
    pub(super) desktop_panel_consumed_buttons: HashSet<(aurea_desktop_api::input::InputDeviceId, u32)>,
    /// Touchpad whose pointer-speed slider currently owns a primary-button drag.
    pub(super) touchpad_speed_drag: Option<aurea_desktop_api::input::InputDeviceId>,
    /// Independent shake-detection history for each physical pointer device.
    pub(super) pointer_shake: aurea_input::MouseShakeManager,
    pub(super) cursor_locate_animation: CursorLocateAnimation,
    pub(super) cursor_trail: CursorTrail,
    /// Keeps frames flowing briefly while the first native cursor asset is decoded and uploaded.
    pub(super) cursor_asset_warmup_until: Option<std::time::Instant>,
    /// Defers output-driven pointer recentering until any active client grab ends.
    pub(super) pointer_recenter_pending: bool,
    /// Current page of display choices shown on touchscreen Settings cards.
    pub(super) touchscreen_output_page: usize,
    /// Active subpage in System Settings > Mouse and Touchpad.
    pub(super) pointing_settings_tab: crate::render::PointingSettingsTab,
    /// Active subpage in System Settings > Keyboard.
    pub(super) keyboard_settings_tab: crate::render::KeyboardSettingsTab,
    /// Immutable keyboard layout catalogue and application state shown in Settings.
    pub(super) keyboard_layout_settings: aurea_desktop_api::input::keyboard::KeyboardLayoutSettingsSnapshot,
    pub(super) keyboard_layout_manager:
        Option<Arc<dyn aurea_desktop_api::input::keyboard::KeyboardLayoutManager>>,
    /// Active guided keyboard-identification prompt, if one is awaiting user input.
    pub(super) keyboard_identification:
        Option<aurea_desktop_api::input::keyboard::KeyboardIdentificationPresentation>,
}
