// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

//! Technology-independent contracts for the user's desktop space.

mod application_menus;
mod context_menu;
mod dock;
mod item;
mod layout;
mod manager;
mod panel_geometry;
mod preferences;
mod stacks;
mod trash_state;
mod wallpaper_preferences;
mod window_preview_layout;

pub use application_menus::{ApplicationMenuBarController, ApplicationMenuBarSnapshot};
pub use context_menu::{
    DesktopContextMenuItem, DesktopContextMenuLayout, DesktopContextMenuRegion,
};
pub use dock::{
    DOCK_FAVORITE_SLOT_COUNT, DesktopApplication, DesktopApplicationsController,
    DesktopApplicationsSnapshot, DockAudioSnapshot, DockBluetoothActivity, DockBluetoothSnapshot,
    DockEthernetSpeed, DockFavoriteDrag, DockFavoritesController, DockFavoritesSnapshot,
    DockFloatingPanelTransform, DockMotionPresentation, DockNetworkState, DockPresentation,
    DockPresentationController, DockPresentationMode, DockPresentationRect, DockPresentationStyle,
    DockPreviewController, DockPreviewPanelLayout, DockPreviewPresentation, DockPreviewSnapshot,
    DockPreviewWindow, DockQuickSettingsLayout, DockQuickSettingsModule,
    DockQuickSettingsModuleSpec, DockServiceKind, DockServiceSnapshot, DockSystemControl,
    DockSystemStatusController, DockSystemStatusSnapshot, DockWindowId, DockWindowSnapshot,
    DockWindowsController, LauncherPresentation,
};
pub use item::{DesktopItem, DesktopItemId, DesktopItemKind, DesktopPosition};
pub use layout::{DesktopHitTest, DesktopPoint, DesktopRect};
pub use manager::{DesktopManager, DesktopManagerError};
pub use panel_geometry::DesktopPanelPlacement;
pub use preferences::{DesktopPreferences, StackGrouping};
pub use stacks::{DesktopStack, DesktopStackCategory, DesktopStackId};
pub use trash_state::DesktopTrashState;
pub use wallpaper_preferences::{
    WallpaperPreferences, WallpaperPreferencesSink, WallpaperScaleMode,
};
pub use window_preview_layout::{
    DesktopWindowPreview, DesktopWindowPreviewInput, DesktopWindowPreviewLayout,
};
