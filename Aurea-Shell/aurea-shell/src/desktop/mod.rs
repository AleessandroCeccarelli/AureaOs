// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Platform-independent desktop state shared by native shell surfaces.

mod application_catalog;
mod bluetooth;
mod dock;
mod launcher;
mod night_light;
mod panels;
mod run_dialog;
mod settings_registry;
pub mod settings;
mod system_settings;
mod trash;
mod trash_artwork;
mod workspace;

pub use application_catalog::{ApplicationCatalog, InstalledApplication};
pub use bluetooth::{
    BluetoothAdapterState, BluetoothDeviceState, BluetoothInventoryState,
    BluetoothPairingPromptKind, BluetoothPairingPromptState,
};
pub use dock::{
    AudioStatus, BluetoothActivity, BluetoothStatus, ConnectedDevice, DockAppearance,
    DockDisplayScope, DockLayout, DockManager, DockMode, DockMotion, DockMotionFrame,
    DockPreviewManager, DockRect, DockSection, DockState, DockWindowId, EthernetLinkSpeed,
    LauncherMark, NetworkStatus, QuickLaunch, QuickLaunchApp, QuickSetting, QuickSettings,
    RunningApp, RunningAppGroup, RunningApps, SystemService, SystemServiceGroups,
    SystemServiceKind, SystemStatus, WindowPreviewGroupRequest, WindowPreviewItem,
    WindowPreviewMode, WindowPreviewPanelLayout, WindowPreviewRect, WindowPreviewRequest,
    WindowPreviews, WirelessSignalLevel,
};
pub use launcher::{LauncherApplicationDrag, LauncherQuery, LauncherSelection, LauncherState};
pub use night_light::{
    NightLightMode, NightLightSchedule, NightLightScheduleError, NightLightState,
};
pub use panels::{DesktopPanel, DesktopPanelState};
pub use run_dialog::{RUN_DIALOG_MAX_QUERY_CHARS, RunDialogResolution, resolve_application_query};
pub use settings_registry::{
    SettingsModuleAvailability, SettingsModuleDescriptor, SettingsModuleRegistry,
};
pub use system_settings::{SettingsCategory, SystemSettings};
pub use trash::TrashContentsState;
pub use workspace::{WORKSPACE_COUNT, WorkspaceId, WorkspaceManager};

/// Desktop appearance preference.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DesktopTheme {
    #[default]
    Light,
    Dark,
}

/// State composed by the desktop shell and consumed by its presentation layer.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DesktopState {
    pub dock: DockState,
    pub system_status: SystemStatus,
    pub bluetooth: BluetoothInventoryState,
    pub launcher: LauncherState,
    pub workspaces: WorkspaceManager,
    pub panels: DesktopPanelState,
    pub theme: DesktopTheme,
    pub night_light: NightLightState,
    pub settings: SystemSettings,
    pub settings_modules: SettingsModuleRegistry,
    pub trash_contents: TrashContentsState,
    selected_item_id: Option<String>,
}

impl DesktopState {
    /// Returns the identifier of the currently selected desktop item.
    pub fn selected_item_id(&self) -> Option<&str> {
        self.selected_item_id.as_deref()
    }

    /// Selects one desktop item by its stable identifier.
    pub fn select_item(&mut self, id: impl Into<String>) {
        self.selected_item_id = Some(id.into());
    }

    /// Clears the current desktop item selection.
    pub fn clear_item_selection(&mut self) {
        self.selected_item_id = None;
    }

    /// Toggles the launcher without changing the current workspace.
    pub fn toggle_launcher(&mut self) {
        self.launcher.toggle();
    }

    /// Closes transient desktop panels.
    pub fn dismiss_panels(&mut self) {
        self.launcher.close();
        self.panels.close();
        self.settings.close();
    }

    /// Switches between the two supported appearance preferences.
    pub fn toggle_theme(&mut self) {
        self.theme = match self.theme {
            DesktopTheme::Light => DesktopTheme::Dark,
            DesktopTheme::Dark => DesktopTheme::Light,
        };
    }

    /// Resolves the Dock material and foreground colors from the active desktop theme.
    pub fn dock_appearance(&self) -> DockAppearance {
        DockAppearance::for_theme(self.theme)
    }

    /// Builds the renderer-independent Dock snapshot for one output frame.
    ///
    /// The caller supplies output-local logical dimensions and current pointer
    /// and fullscreen state. This keeps policy in the shell and graphics out
    /// of the shared desktop API.
    pub fn dock_presentation(
        &self,
        output_size: (f32, f32),
        fullscreen_window: bool,
        pointer_at_screen_edge: bool,
        pointer_position: (f32, f32),
    ) -> Option<aurea_desktop_api::desktop::DockPresentation> {
        use aurea_desktop_api::desktop::{
            DockPresentation, DockPresentationMode, DockPresentationRect,
        };

        let appearance = self.dock_appearance();
        let layout = DockLayout::for_output(output_size, appearance)?;
        let visible = self.dock.is_visible_for_layout(
            fullscreen_window,
            pointer_at_screen_edge,
            layout.contains_pointer(pointer_position),
        );
        let mode = match self.dock.mode() {
            DockMode::Intelligent => DockPresentationMode::Intelligent,
            DockMode::AlwaysVisible => DockPresentationMode::AlwaysVisible,
            DockMode::AutoHide => DockPresentationMode::AutoHide,
        };
        let surface = layout.surface();
        let mark = layout.launcher_mark();

        Some(DockPresentation {
            visible,
            quick_launch_count: self.dock.quick_launch().entries().len(),
            mode,
            surface: DockPresentationRect {
                x: surface.x,
                y: surface.y,
                width: surface.width,
                height: surface.height,
            },
            launcher_mark: DockPresentationRect {
                x: mark.x,
                y: mark.y,
                width: mark.width,
                height: mark.height,
            },
            surface_rgb: appearance.surface_rgb,
            surface_opacity: appearance.surface_opacity,
            border_rgb: appearance.border_rgb,
            text_rgb: appearance.text_rgb,
            corner_radius: appearance.corner_radius,
        })
    }

    /// Selects the Trash artwork for the current theme and content state.
    pub fn trash_artwork_svg(&self) -> &'static [u8] {
        trash_artwork::svg(self.theme, self.trash_contents)
    }

    /// Updates the visual Trash state supplied by the Trash service.
    pub fn set_trash_contents(&mut self, state: TrashContentsState) {
        self.trash_contents = state;
    }
}
