// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Collects mapped surfaces into a renderable scene.

mod builder;
mod clipboard_flyout;
mod cursor;
mod notifications;

mod emoji;
mod presentation;
mod shell;
mod system;
#[cfg(test)]
#[path = "../../../tests/unit/render/scene_tests.rs"]
mod tests;
mod windows;
mod workspace;
#[cfg(feature = "drm")]
pub use presentation::OrderedSurfaceBufferSnapshot;
pub use presentation::{
    SnapAssistPresentation, TabGroupPresentation, WindowChromePresentation, WindowFocusPresentation,
};

use super::{cursor as render_cursor, surface_tree};
use aurea_desktop_api::credential_interaction::SecretInputSnapshot;
use aurea_desktop_api::window_style::WindowTransitionFrame;

use aurea_desktop_api::{
    desktop::{
        DesktopContextMenuLayout, DockMotionPresentation, DockPresentation,
        DockSystemStatusSnapshot, DockWindowSnapshot, LauncherPresentation,
    },
    desktop_interaction::{
        BluetoothSettingsPresentation, DesktopPanelKind, InputMethodAvailability,
        PermissionConsentPresentation, PowerConfirmationPresentation, SettingsSection,
    },
};

use crate::desktop::{DesktopItemsSnapshot, DesktopSnapshot, DesktopTheme};

use smithay::{
    desktop::Window,
    input::pointer::{CursorImageStatus, CursorImageSurfaceData},
    reexports::wayland_server::{Resource, protocol::wl_surface::WlSurface},
    utils::{IsAlive, Logical, Point},
    wayland::{
        compositor::with_states,
        shell::xdg::{ToplevelSurface, XdgToplevelSurfaceData},
    },
};

use aurea_human_interfaces::{
    application_menu::ApplicationMenuBarPresentation,
    localization::{Locale, SettingsText},
};

use crate::{input::cursor_trail::CursorTrailSample, output::OutputTransform, window_manager::WindowManager};

/// Active subpage in the unified Pointing Settings workspace.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PointingSettingsTab {
    #[default]
    Mouse,
    Touchpad,
    Touchscreen,
    TabletPen,
}

/// Active subpage in System Settings > Keyboard.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum KeyboardSettingsTab {
    #[default]
    Layout,
    Shortcuts,
}

type CursorSurfacePresentation = (WlSurface, Point<i32, Logical>, Point<i32, Logical>);

/// Immutable desktop, context-menu, mapped-surface and pointer state for one rendering pass.
pub struct RenderScene<'a> {
    pub(super) desktop: DesktopSnapshot,
    pub(super) desktop_items: DesktopItemsSnapshot,
    pub(super) dock: Option<DockPresentation>,
    pub(super) dock_previews: Option<aurea_desktop_api::desktop::DockPreviewPresentation>,
    /// Window temporarily isolated by Dock Peek; this never changes WindowManager focus.
    pub(super) dock_peek_window_id: Option<u64>,
    pub(super) dock_system_status: DockSystemStatusSnapshot,
    pub(super) dock_favorites: aurea_desktop_api::desktop::DockFavoritesSnapshot,
    pub(super) applications: aurea_desktop_api::desktop::DesktopApplicationsSnapshot,
    pub(super) dock_windows: Vec<DockWindowSnapshot>,
    pub(super) dock_motion: DockMotionPresentation,
    /// Shared horizontal offset of the Dock running-app viewport for this frame.
    pub(super) dock_running_apps_scroll_offset: f32,
    pub(super) launcher: LauncherPresentation,
    pub(super) dock_quick_settings: LauncherPresentation,
    pub(super) context_menu: Option<DesktopContextMenuLayout>,
    /// Focused application's immutable, localized menu-bar presentation for this frame.
    pub(super) application_menu_bar: Option<ApplicationMenuBarPresentation>,
    pub(super) active_panel: Option<DesktopPanelKind>,
    pub(super) settings_section: SettingsSection,
    pub(super) pointing_settings_tab: PointingSettingsTab,
    pub(super) keyboard_settings_tab: KeyboardSettingsTab,
    /// Authoritative software keyboard layout state for Settings.
    pub(super) keyboard_layout_settings:
        aurea_desktop_api::input::keyboard::KeyboardLayoutSettingsSnapshot,
    /// Shared user-editable global shortcut catalogue captured for this frame.
    pub(super) keyboard_shortcut_settings:
        aurea_desktop_api::input::keyboard::KeyboardShortcutSettingsSnapshot,
    pub(super) keyboard_shortcut_capture_id: Option<String>,
    /// Active guided keyboard-identification prompt rendered above the desktop.
    pub(super) keyboard_identification:
        Option<aurea_desktop_api::input::keyboard::KeyboardIdentificationPresentation>,
    pub(super) bluetooth_settings: BluetoothSettingsPresentation,
    /// Connected pointing-device inventory captured for the Settings page.
    pub(super) pointing_devices: Vec<aurea_desktop_api::input::InputDeviceDescriptor>,
    /// Connected and enabled display outputs available for touchscreen assignment.
    pub(super) touchscreen_output_choices: Vec<(u128, String)>,
    /// Complete enabled-output inventory, retained for assignment status labels.
    pub(super) touchscreen_all_output_choices: Vec<(u128, String)>,
    /// Current page and total pages in the touchscreen display selector.
    pub(super) touchscreen_output_page: (usize, usize),
    /// Currently resolved display assignment for each connected touchscreen.
    pub(super) touchscreen_output_assignments:
        Vec<(aurea_desktop_api::input::InputDeviceId, Option<u128>, bool)>,
    /// Live guided touchscreen calibration state: device, accepted samples, next target, candidate ready.
    pub(super) touchscreen_calibrations: Vec<(
        aurea_desktop_api::input::InputDeviceId,
        usize,
        Option<(f64, f64)>,
        bool,
    )>,
    /// Logical output origins owning active touchscreen calibration sessions.
    pub(super) touchscreen_calibration_output_origins: Vec<(
        aurea_desktop_api::input::InputDeviceId,
        i32,
        i32,
        OutputTransform,
    )>,
    /// Effective persisted pen profiles for connected tablet devices.
    pub(super) pen_settings: Vec<(
        aurea_desktop_api::input::InputDeviceId,
        aurea_desktop_api::input::PenSettings,
    )>,
    /// Effective per-device touchpad gesture profiles captured for Settings.
    pub(super) touchpad_gesture_profiles: Vec<(
        aurea_desktop_api::input::InputDeviceId,
        aurea_desktop_api::input::GestureProfile,
    )>,
    /// Effective per-device touchpad profiles captured for Settings.
    pub(super) touchpad_settings: Vec<(
        aurea_desktop_api::input::InputDeviceId,
        aurea_desktop_api::input::TouchpadSettings,
    )>,
    /// Effective per-device mouse profiles captured for Settings.
    pub(super) pointer_settings: Vec<(
        aurea_desktop_api::input::InputDeviceId,
        aurea_desktop_api::input::PointerSettings,
    )>,
    /// Auxiliary mouse buttons observed from real input events for this frame.
    pub(super) observed_pointer_buttons: Vec<(
        aurea_desktop_api::input::InputDeviceId,
        Vec<(u32, aurea_desktop_api::input::PointerButtonAction)>,
    )>,
    pub(super) secret_input: Option<SecretInputSnapshot>,
    pub(super) snap_layout_selected_index: usize,
    pub(super) emoji_picker_query: String,
    pub(super) emoji_picker_category: String,
    pub(super) emoji_picker_recents: Vec<String>,
    /// Whether clipboard history is on (Privacy settings row).
    pub(super) clipboard_history_enabled: bool,
    /// Launcher clipboard-history flyout, present only while it is open.
    pub(super) clipboard_flyout:
        Option<aurea_desktop_api::desktop_interaction::ClipboardHistoryPanelSnapshot>,
    /// Notification toasts on screen, newest first.
    pub(super) notification_toasts: aurea_desktop_api::desktop_interaction::ToastSnapshot,
    /// System OSD (volume, brightness) while it is visible.
    pub(super) notification_settings:
        aurea_desktop_api::desktop_interaction::NotificationSettingsSnapshot,
    pub(super) quick_tiles: aurea_desktop_api::desktop_interaction::QuickTilesSnapshot,
    pub(super) quick_sliders: aurea_desktop_api::desktop_interaction::QuickSlidersSnapshot,
    pub(super) notification_center: aurea_desktop_api::desktop_interaction::CenterSnapshot,
    pub(super) system_osd: Option<aurea_desktop_api::desktop_interaction::OsdSnapshot>,
    pub(super) emoji_picker_selected_index: usize,
    pub(super) emoji_picker_selected_variant_index: usize,
    pub(super) emoji_picker_input_availability: InputMethodAvailability,
    pub(super) power_confirmation: Option<PowerConfirmationPresentation>,
    pub(super) permission_consent: Option<PermissionConsentPresentation>,
    pub(super) workspace_osd: Option<u8>,
    pub(super) workspace_transition: Option<(f64, i8)>,
    pub(super) drag_preview: Option<crate::tiling::drag::DragPreview>,
    pub(super) reduced_motion: bool,
    pub(super) reduced_transparency: bool,
    pub(super) snap_assist: Option<SnapAssistPresentation>,
    pub(super) context_menu_theme: DesktopTheme,
    pub(super) window_management: aurea_desktop_api::window_management::WindowManagementPreferences,
    pub(super) active_workspace: usize,
    pub(super) locale: Locale,
    pub(super) toplevels: Vec<RenderToplevel<'a>>,
    pub(super) keyboard_focus: Option<WindowFocusPresentation>,
    pub(super) window_style: aurea_desktop_api::window_style::WindowStyleSnapshot,
    pub(super) tab_groups: Vec<TabGroupPresentation>,
    pub(super) snap_group_members: Vec<(String, usize)>,
    pub(super) window_chrome: Vec<WindowChromePresentation>,
    pub(super) cursor_surface: Option<CursorSurfacePresentation>,
    pub(super) native_cursor_location: Option<Point<i32, Logical>>,
    pub(super) native_cursor_pointer_location: Option<Point<f64, Logical>>,
    pub(super) native_cursor_asset: Option<&'static str>,
    pub(super) native_cursor_scale: f64,
    pub(super) cursor_trail: Vec<CursorTrailSample>,
}

/// Protocol resource paired with an authoritative native window snapshot.
/// The native service chooses membership, stacking and geometry; this borrowed
/// toplevel is retained only as the Wayland rendering resource.
pub(crate) struct NativeWindowRenderTarget<'a> {
    pub(crate) surface: &'a ToplevelSurface,
    pub(crate) dock_window_id: u64,
    pub(crate) geometry: aurea_windowing::WindowGeometry,
    pub(crate) maximized: bool,
}

pub(super) struct RenderToplevel<'a> {
    pub(super) surface: &'a ToplevelSurface,
    pub(super) location: Point<i32, Logical>,
    pub(super) dock_window_id: u64,
    pub(super) transition: Option<WindowTransitionFrame>,
}

fn stable_surface_id(surface: &WlSurface) -> String {
    use std::hash::{Hash, Hasher};
    let mut identity = std::collections::hash_map::DefaultHasher::new();
    surface.id().hash(&mut identity);
    format!("{:016x}", identity.finish())
}
